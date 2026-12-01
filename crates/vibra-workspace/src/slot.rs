//! The slot grammar of query subjects and edits: [`Subject`], its parser
//! [`parse_subject`], and [`resolve`], the one resolver `query` and every
//! edit call.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q48: a subject is a position
//! `path:offset`, `@workspace`, a registered diagnostic code, or an atom
//! whose parts are keys, each at the node the parts before it reached, read
//! by the kind of collection at the node and its key schema. The table of
//! Q48 is one match per collection kind: `select` for the nodes of a
//! module's tree, `layout` for units and directories of modules, and
//! `data_step` for data values.
//!
//! The layout is a function of the captured module files (Q52): a directory
//! holds modules when a captured module lies beneath it, and no directory is
//! listed. Candidates are built from the syntax tree in source order, before
//! resolution keeps one, so an ordinal counts what the source holds.
//!
//! Nothing here reads a file: every byte comes from the capture.

use std::str::FromStr;

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_resolve::implementation_name;
use vibra_syntax::canonical::type_expr_nodes;
use vibra_syntax::source::keyword::{
    IMPLEMENTATION_MEMBER_EXCLUDED, INTERFACE_MEMBER_EXCLUDED, SECTIONS,
    SIGNATURE_SECTIONS, STANDARD_LIBRARY_SECTIONS, admissible_sections, is_section,
    section_rank,
};
use vibra_syntax::source::{
    AssocChoice, AssocType, Atom, AtomPart, Callable, CallableKind, Case, Construct,
    Declaration, Impl, InterfaceDecl, Module, ModuleLet, Test, TypeDecl, Use,
    is_construct,
};
use vibra_syntax::{
    CstNode, DataValue, IntegerLiteral, RecordSchema, Slot as DataSlot, SyntaxKind,
    TypedNode, TypedValue, decode, parse_data, parse_source,
};

use crate::format_plan::WorkspaceCapture;
use crate::project::project_schema;
use crate::snapshot::{SourceFile, SourceUnit, TESTS_ROOT, UnitKind};

/// The atom of the workspace subject.
pub const WORKSPACE: &str = "@workspace";

/// A subject: a position, `@workspace`, a registered diagnostic code, or an
/// atom that names a slot, its parts borrowed from the subject's text.
#[derive(Debug)]
pub enum Subject<'a> {
    /// An atom that names a slot, by its parts.
    Atom(Vec<AtomPart<'a>>),
    /// `path:offset`: a byte offset into the document at a workspace path.
    Position {
        /// The workspace path, with `/` between names.
        path: &'a str,
        /// The byte offset.
        offset: usize,
    },
    /// An atom that is a registered diagnostic code.
    DiagnosticCode(DiagnosticCode),
    /// `@workspace`.
    Workspace,
}

/// A subject that is none of the four forms: invalid input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidSubject(String);

impl InvalidSubject {
    /// What is wrong with the subject.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for InvalidSubject {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The subject `text` is: an atom is read by the reader of the atom grammar
/// (`@workspace` and a registered code before any slot), anything else is a
/// position. The parse touches no file.
///
/// # Errors
///
/// [`InvalidSubject`] for text that is not one atom, or not a confined path
/// with `/`, a `:`, and a decimal offset.
pub fn parse_subject(text: &str) -> Result<Subject<'_>, InvalidSubject> {
    if text.starts_with('@') {
        let atom = read_atom(text)
            .ok_or_else(|| InvalidSubject(format!("`{text}` is not one atom")))?;
        let canonical = atom.canonical().unwrap_or_default();
        if canonical == WORKSPACE {
            return Ok(Subject::Workspace);
        }
        if let Ok(code) = DiagnosticCode::from_str(&canonical) {
            return Ok(Subject::DiagnosticCode(code));
        }
        let parts = atom.parts();
        if parts.is_empty() {
            return Err(InvalidSubject(format!("`{text}` is not one atom")));
        }
        return Ok(Subject::Atom(parts));
    }
    let position = || {
        InvalidSubject(format!(
            "`{text}` is no subject: a subject is an atom or `path:offset`"
        ))
    };
    let (path, offset) = text.rsplit_once(':').ok_or_else(position)?;
    if offset.is_empty() || !offset.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(position());
    }
    let offset = offset.parse::<usize>().map_err(|_| position())?;
    if !is_confined(path) {
        return Err(position());
    }
    Ok(Subject::Position { path, offset })
}

/// Whether `path` is a relative path with `/` between non-empty names, none
/// of them `.` or `..`.
fn is_confined(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|name| !name.is_empty() && name != "." && name != "..")
}

/// The atom `text` is, when it is exactly one atom of the data grammar.
fn read_atom(text: &str) -> Option<Atom<'_>> {
    let document = parse_data(None, text.as_bytes());
    if !document.diagnostics().is_empty() {
        return None;
    }
    let whole = ByteSpan::new(0, text.len());
    match document.root().map(CstNode::children) {
        Some([node]) if node.span() == whole => Atom::of(node, text),
        _ => None,
    }
}

/// The kind of node a slot holds: the kind the fragment parser of an edit
/// takes for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// A directory of modules, which no edit takes: it is no container of
    /// items and nothing to replace or remove.
    ModuleDirectory,
    /// A module file, existing or to create.
    Module,
    /// A `use` form.
    Use,
    /// A `type` declaration.
    Type,
    /// An `interface` declaration.
    Interface,
    /// A `fn`, top-level or a member.
    Fn,
    /// A `proc`, top-level or a member.
    Proc,
    /// A module value.
    Let,
    /// A `test`.
    Test,
    /// A `case` of a variant type.
    Case,
    /// An associated type of an interface.
    AssociatedType,
    /// An `impl` block.
    Impl,
    /// The choice of an associated type in an `impl` block.
    AssociatedChoice,
    /// The section its reserved word introduces, written or absent.
    Section(&'static str),
    /// A confined data document as a whole.
    DataDocument,
    /// A value inside a data document.
    DataValue,
    /// The smallest node that contains a position.
    Position,
}

/// A slot resolved against the capture: the document, the span its node
/// occupies (empty for an absent optional section, for a module to create,
/// and for a directory of modules), and the kind of node it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The workspace path of the document, with `/`; of the directory for a
    /// directory of modules.
    pub path: String,
    /// The span the node occupies.
    pub span: ByteSpan,
    /// The kind of node.
    pub kind: SlotKind,
    /// Whether the node exists: `false` for a module to create.
    pub exists: bool,
}

/// One candidate of a part that selected several: its document and span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The workspace path of the document.
    pub path: String,
    /// The candidate's span.
    pub span: ByteSpan,
}

/// Why a subject names no slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotRefusal {
    /// A part selects nothing, or the subject names no slot: invalid input.
    InvalidInput(String),
    /// A part selects several candidates and no ordinal settles which, in
    /// source order.
    Ambiguous(Vec<Candidate>),
}

fn nothing(at: &str, part: &AtomPart<'_>) -> SlotRefusal {
    SlotRefusal::InvalidInput(format!("{} selects nothing at {at}", describe(part)))
}

fn describe(part: &AtomPart<'_>) -> String {
    match part {
        AtomPart::Word(word) => format!("the word `{word}`"),
        AtomPart::Text(text) => format!("the string {text:?}"),
        AtomPart::Value(_) => "a value part".to_owned(),
    }
}

/// Resolves `subject` against `capture`, the one resolver of every query
/// and edit: an atom part by part from the root, a position to the smallest
/// node that contains it.
///
/// # Errors
///
/// [`SlotRefusal::InvalidInput`] when a part selects nothing, a position is
/// not in a captured document, or the subject is `@workspace` or a code,
/// which name no slot; [`SlotRefusal::Ambiguous`] when a part selects
/// several candidates and no ordinal follows it.
pub fn resolve(
    capture: &WorkspaceCapture,
    subject: &Subject<'_>,
) -> Result<Slot, SlotRefusal> {
    match subject {
        Subject::Atom(parts) => resolve_atom(capture, parts),
        Subject::Position { path, offset } => resolve_position(capture, path, *offset),
        Subject::DiagnosticCode(_) | Subject::Workspace => Err(
            SlotRefusal::InvalidInput("the subject names no slot".to_owned()),
        ),
    }
}

fn resolve_atom(
    capture: &WorkspaceCapture,
    parts: &[AtomPart<'_>],
) -> Result<Slot, SlotRefusal> {
    let Some((first, rest)) = parts.split_first() else {
        return Err(SlotRefusal::InvalidInput("the atom has no part".to_owned()));
    };
    match first {
        AtomPart::Text(path) => resolve_data(capture, path, rest),
        AtomPart::Word(word) => layout(capture, word, rest),
        AtomPart::Value(_) => Err(nothing("the root", first)),
    }
}

// ---------------------------------------------------------------------------
// Positions.

/// The document at `path` with its mode: a captured module, the root's
/// project file, or the project file of a `@path` dependency.
fn captured_document<'c>(
    capture: &'c WorkspaceCapture,
    path: &str,
) -> Option<(&'c [u8], bool)> {
    if let Some(module) = capture.snapshot().and_then(|snapshot| {
        snapshot.modules().find(|module| module.source_id() == path)
    }) {
        return Some((module.bytes(), true));
    }
    data_document(capture, path).map(|bytes| (bytes, false))
}

fn resolve_position(
    capture: &WorkspaceCapture,
    path: &str,
    offset: usize,
) -> Result<Slot, SlotRefusal> {
    let (bytes, source) = captured_document(capture, path).ok_or_else(|| {
        SlotRefusal::InvalidInput(format!(
            "`{path}` is no module of a local unit and no project file of a local package"
        ))
    })?;
    let text = std::str::from_utf8(bytes)
        .map_err(|_| SlotRefusal::InvalidInput(format!("`{path}` is not UTF-8")))?;
    if offset > text.len() || !text.is_char_boundary(offset) {
        return Err(SlotRefusal::InvalidInput(format!(
            "offset {offset} is past the end of `{path}` or inside a character"
        )));
    }
    let document = if source {
        parse_source(Some(path), bytes)
    } else {
        parse_data(Some(path), bytes)
    };
    let span = document.root().map_or(ByteSpan::empty_at(offset), |root| {
        node_at(root, offset).span()
    });
    Ok(Slot {
        path: path.to_owned(),
        span,
        kind: SlotKind::Position,
        exists: true,
    })
}

/// The smallest node that contains `offset`, a loop and no recursion: at
/// each level a zero-width child at the offset first, then the child whose
/// span holds it, then, at the end of the node, the child that ends there.
fn node_at(root: &CstNode, offset: usize) -> &CstNode {
    let mut node = root;
    loop {
        let children = node.children();
        let next = children
            .iter()
            .find(|child| child.span().is_empty() && child.span().start() == offset)
            .or_else(|| children.iter().find(|child| child.span().contains(offset)))
            .or_else(|| {
                children
                    .iter()
                    .rev()
                    .find(|child| {
                        !child.span().is_empty() && child.span().end() == offset
                    })
                    .filter(|_| node.span().end() == offset)
            });
        match next {
            Some(child) => node = child,
            None => return node,
        }
    }
}

// ---------------------------------------------------------------------------
// Units and directories of modules.

/// The module path of `words` beneath the unit `unit`: `@app.deep.util`.
fn module_path(unit: &str, words: &[&str]) -> String {
    let mut path = unit.to_owned();
    for word in words {
        path.push('.');
        path.push_str(word);
    }
    path
}

/// The directory of the unit's modules, from a captured module, the
/// project's target, or the test root.
fn unit_root(capture: &WorkspaceCapture, unit: &SourceUnit) -> Option<String> {
    if let Some(module) = unit.modules().first() {
        let words = module
            .path()
            .strip_prefix(unit.name())
            .and_then(|rest| rest.strip_prefix('.'))?;
        let relative = format!("{}.vib", words.replace('.', "/"));
        return module
            .source_id()
            .strip_suffix(&relative)
            .and_then(|root| root.strip_suffix('/'))
            .map(str::to_owned);
    }
    match unit.kind() {
        UnitKind::Tests => Some(TESTS_ROOT.to_owned()),
        UnitKind::Bin | UnitKind::Lib => capture.project().and_then(|project| {
            project
                .project()
                .targets()
                .iter()
                .find(|target| target.name() == unit.name())
                .map(|target| target.root().trim_end_matches('/').to_owned())
        }),
        UnitKind::Dependency => None,
    }
}

/// The node kinds unit and directory of modules: a word selects the
/// directory of modules of that name when a captured module lies beneath
/// it, else the module file of that name; a word naming neither, followed
/// by another part, is a virtual directory; the last word under a virtual
/// directory, or naming nothing, is the module to create. A part after a
/// module file is a lookup in it.
fn layout(
    capture: &WorkspaceCapture,
    unit_word: &str,
    rest: &[AtomPart<'_>],
) -> Result<Slot, SlotRefusal> {
    let snapshot = capture.snapshot().ok_or_else(|| {
        SlotRefusal::InvalidInput("the workspace has no snapshot".to_owned())
    })?;
    let unit_name = format!("@{unit_word}");
    let unit = snapshot
        .units()
        .iter()
        .find(|unit| unit.name() == unit_name)
        .ok_or_else(|| {
            SlotRefusal::InvalidInput(format!("`{unit_name}` names no unit"))
        })?;
    let mut words: Vec<&str> = Vec::new();
    let mut virtual_directory = false;
    for (index, part) in rest.iter().enumerate() {
        let AtomPart::Word(word) = part else {
            return Err(nothing("a directory of modules", part));
        };
        words.push(word);
        if !virtual_directory {
            let path = module_path(unit.name(), &words);
            let beneath = format!("{path}.");
            if unit
                .modules()
                .iter()
                .any(|module| module.path().starts_with(&beneath))
            {
                continue;
            }
            if let Some(file) =
                unit.modules().iter().find(|module| module.path() == path)
            {
                return in_module(
                    unit,
                    file,
                    rest.get(index + 1..).unwrap_or_default(),
                );
            }
            virtual_directory = true;
        }
    }
    let root = unit_root(capture, unit).ok_or_else(|| {
        SlotRefusal::InvalidInput(format!("the root of `{}` is not known", unit.name()))
    })?;
    let mut path = root;
    for word in &words {
        path.push('/');
        path.push_str(word);
    }
    if virtual_directory {
        path.push_str(".vib");
        return Ok(Slot {
            path,
            span: ByteSpan::empty_at(0),
            kind: SlotKind::Module,
            exists: false,
        });
    }
    Ok(Slot {
        path,
        span: ByteSpan::empty_at(0),
        kind: SlotKind::ModuleDirectory,
        exists: true,
    })
}

// ---------------------------------------------------------------------------
// Source nodes.

/// What a member is nested in, which decides the sections it admits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Module,
    Type,
    Interface,
    Impl,
}

/// An owner of `impl` blocks.
#[derive(Clone, Copy, Debug)]
enum Implementor<'a> {
    Type(TypeDecl<'a>),
    Interface(InterfaceDecl<'a>),
}

/// A node of a module's tree that a part reaches.
#[derive(Clone, Copy, Debug)]
enum Item<'a> {
    Module(Module<'a>),
    Use(Use<'a>),
    Type(TypeDecl<'a>),
    Interface(InterfaceDecl<'a>),
    Callable(Callable<'a>, Owner),
    Let(ModuleLet<'a>),
    Test(Test<'a>),
    Case(Case<'a>),
    AssocType(AssocType<'a>),
    Impls(Implementor<'a>),
    Impl(Impl<'a>),
    Choice(AssocChoice<'a>),
    Section(&'static str, ByteSpan),
}

impl Item<'_> {
    /// The span the node occupies; the owner's for the set of its blocks.
    fn span(&self) -> ByteSpan {
        match self {
            Self::Module(module) => module.root().span(),
            Self::Use(view) => view.construct().span(),
            Self::Type(view) | Self::Impls(Implementor::Type(view)) => {
                view.node().span()
            }
            Self::Interface(view) | Self::Impls(Implementor::Interface(view)) => {
                view.node().span()
            }
            Self::Callable(view, _) => view.node().span(),
            Self::Let(view) => view.node().span(),
            Self::Test(view) => view.node().span(),
            Self::Case(view) => view.node().span(),
            Self::AssocType(view) => view.node().span(),
            Self::Impl(view) => view.node().span(),
            Self::Choice(view) => view.node().span(),
            Self::Section(_, span) => *span,
        }
    }

    /// The kind of slot the node is; `None` for the set of an owner's
    /// blocks, which is no one node.
    fn kind(&self) -> Option<SlotKind> {
        Some(match self {
            Self::Module(_) => SlotKind::Module,
            Self::Use(_) => SlotKind::Use,
            Self::Type(_) => SlotKind::Type,
            Self::Interface(_) => SlotKind::Interface,
            Self::Callable(view, _) => match view.kind() {
                CallableKind::Fn => SlotKind::Fn,
                CallableKind::Proc => SlotKind::Proc,
            },
            Self::Let(_) => SlotKind::Let,
            Self::Test(_) => SlotKind::Test,
            Self::Case(_) => SlotKind::Case,
            Self::AssocType(_) => SlotKind::AssociatedType,
            Self::Impl(_) => SlotKind::Impl,
            Self::Choice(_) => SlotKind::AssociatedChoice,
            Self::Section(keyword, _) => SlotKind::Section(keyword),
            Self::Impls(_) => return None,
        })
    }
}

impl<'a> Item<'a> {
    /// The construct whose sections a reserved word selects; an `impl`
    /// block admits none.
    fn construct(&self) -> Option<Construct<'a>> {
        match self {
            Self::Use(view) => Some(view.construct()),
            Self::Type(view) => Some(view.construct()),
            Self::Interface(view) => Some(view.construct()),
            Self::Callable(view, _) => Some(view.construct()),
            Self::Let(view) => Some(view.construct()),
            Self::Test(view) => Some(view.construct()),
            _ => None,
        }
    }
}

/// The sections that are a declaration's structure rather than a row of
/// `ADMISSIBLE_SECTIONS`, by declaration kind (the source chapter's
/// grammar): the body of a `type`, the signature and body of a callable, the
/// `takes` and body of a `test`, the value of a module `let`, and the alias
/// of a `use`.
const STRUCTURE: &[(&str, &[&str])] = &[
    ("type", &["of"]),
    ("fn", &["do"]),
    ("proc", &["do"]),
    ("test", &["takes", "do"]),
    ("let", &["be"]),
    ("use", &["as"]),
];

/// The section words `item` admits, in canonical order: its row of
/// `ADMISSIBLE_SECTIONS` and its structure, without the sections only the
/// standard library writes (no subject reaches its modules) and those its
/// owner excludes. A variant type's body is its case list, so it admits no
/// `of`.
fn admitted(item: Item<'_>) -> Vec<&'static str> {
    let (kind, owner) = match item {
        Item::Use(_) => ("use", Owner::Module),
        Item::Type(_) => ("type", Owner::Module),
        Item::Interface(_) => ("interface", Owner::Module),
        Item::Impl(_) => ("impl", Owner::Module),
        Item::Callable(view, owner) => (
            match view.kind() {
                CallableKind::Fn => "fn",
                CallableKind::Proc => "proc",
            },
            owner,
        ),
        Item::Let(_) => ("let", Owner::Module),
        Item::Test(_) => ("test", Owner::Module),
        _ => return Vec::new(),
    };
    let signature: &[&'static str] = if matches!(item, Item::Callable(..)) {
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
    let variant = matches!(item, Item::Type(view) if !view.cases().is_empty());
    let mut sections = admissible_sections(kind)
        .unwrap_or_default()
        .iter()
        .chain(signature)
        .chain(structure)
        .copied()
        .filter(|section| !STANDARD_LIBRARY_SECTIONS.contains(section))
        .filter(|section| !excluded.contains(section))
        .filter(|section| !(variant && *section == "of"))
        .collect::<Vec<_>>();
    sections.sort_by_key(|section| rank(section));
    sections
}

/// The canonical rank of a section word; `do`, which closes every body,
/// last.
fn rank(word: &str) -> usize {
    section_rank(word).unwrap_or(SECTIONS.len())
}

fn is_trivia(node: &CstNode) -> bool {
    matches!(node.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
}

/// The section word `node` opens: a section keyword or `do` written as a
/// leaf, or the keyword that begins a section node, generic or typed.
fn opens_section<'t>(node: &CstNode, text: &'t str) -> Option<&'t str> {
    let first = if node.children().is_empty() {
        node
    } else if is_construct(node.kind()) {
        return None;
    } else {
        node.children().iter().find(|child| !is_trivia(child))?
    };
    let word = first.text(text);
    (first.kind() == SyntaxKind::ReservedWord && (word == "do" || is_section(word)))
        .then_some(word)
}

/// The sections written among `children`, in written order, each with its
/// keyword and span: a section node is its own span; a keyword leaf spans
/// to the end of its operand, the last significant node before the next
/// section or nested construct, so `do` spans its body; the parts of a
/// signature (`takes`, `labelled`, `returns`) are sections of their own.
fn written_sections<'t>(
    children: &[CstNode],
    text: &'t str,
) -> Vec<(&'t str, ByteSpan)> {
    let mut written = Vec::new();
    let mut open: Option<(&'t str, ByteSpan)> = None;
    // A signature holds sections and nests no signature, so the stack is at
    // most two deep.
    let mut stack = vec![children.iter()];
    while let Some(level) = stack.last_mut() {
        let Some(child) = level.next() else {
            stack.pop();
            continue;
        };
        if is_trivia(child) {
            continue;
        }
        if child.kind() == SyntaxKind::Signature {
            written.extend(open.take());
            stack.push(child.children().iter());
            continue;
        }
        if let Some(word) = opens_section(child, text) {
            written.extend(open.take());
            if child.children().is_empty() {
                open = Some((word, child.span()));
            } else {
                written.push((word, child.span()));
            }
            continue;
        }
        if is_construct(child.kind()) {
            written.extend(open.take());
            continue;
        }
        if let Some((_, span)) = &mut open {
            *span = span.join(child.span());
        }
    }
    written.extend(open);
    written
}

/// The sections `keyword` selects in `construct` of the document `text`:
/// each written one, or the empty span at its canonical position, after
/// the last written section that precedes it in canonical order, else after
/// the head (the significant nodes before the first section or nested
/// construct), else after the opener.
fn sections_named(
    construct: Construct<'_>,
    keyword: &'static str,
    text: &str,
) -> Vec<ByteSpan> {
    let contents = construct.contents();
    let sections = written_sections(contents, text);
    let selected = sections
        .iter()
        .filter(|(word, _)| *word == keyword)
        .map(|(_, span)| *span)
        .collect::<Vec<_>>();
    if !selected.is_empty() {
        return selected;
    }
    let head = contents
        .iter()
        .filter(|child| !is_trivia(child))
        .take_while(|child| {
            child.kind() != SyntaxKind::Signature
                && opens_section(child, text).is_none()
                && !is_construct(child.kind())
        })
        .last()
        .map(|node| node.span().end());
    let at = sections
        .iter()
        .filter(|(word, _)| rank(word) < rank(keyword))
        .map(|(_, span)| span.end())
        .max()
        .or(head)
        .unwrap_or_else(|| construct.keyword_span().end());
    vec![ByteSpan::empty_at(at)]
}

/// The members, cases, associated types, and choices of `item` named
/// `word`, in source order.
fn members_named<'a>(item: Item<'a>, word: &str) -> Vec<Item<'a>> {
    let named = |name: Option<vibra_syntax::source::Ident<'_>>| {
        name.is_some_and(|name| name.text() == word)
    };
    let mut members = Vec::new();
    match item {
        Item::Type(view) => {
            members.extend(
                view.cases()
                    .into_iter()
                    .filter(|case| named(case.name()))
                    .map(Item::Case),
            );
            members.extend(
                view.members()
                    .into_iter()
                    .filter(|member| named(member.name()))
                    .map(|member| Item::Callable(member, Owner::Type)),
            );
        }
        Item::Interface(view) => {
            members.extend(
                view.assoc_types()
                    .into_iter()
                    .filter(|assoc| named(assoc.name()))
                    .map(Item::AssocType),
            );
            members.extend(
                view.members()
                    .into_iter()
                    .filter(|member| named(member.name()))
                    .map(|member| Item::Callable(member, Owner::Interface)),
            );
        }
        Item::Impl(view) => {
            members.extend(
                view.choices()
                    .into_iter()
                    .filter(|choice| named(choice.name()))
                    .map(Item::Choice),
            );
            members.extend(
                view.members()
                    .into_iter()
                    .filter(|member| named(member.name()))
                    .map(|member| Item::Callable(member, Owner::Impl)),
            );
        }
        _ => {}
    }
    members
}

/// The bindings of `module` named `word`: its declarations and imports, a
/// reserved name included.
fn bindings_named<'a>(module: Module<'a>, word: &str) -> Vec<Item<'a>> {
    module
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Use(view) => {
                (view.name() == Some(word)).then_some(Item::Use(view))
            }
            Declaration::Type(view) => view
                .name()
                .filter(|name| name.text() == word)
                .map(|_| Item::Type(view)),
            Declaration::Interface(view) => view
                .name()
                .filter(|name| name.text() == word)
                .map(|_| Item::Interface(view)),
            Declaration::Fn(view) | Declaration::Proc(view) => view
                .name()
                .filter(|name| name.text() == word)
                .map(|_| Item::Callable(view, Owner::Module)),
            Declaration::Let(view) => view
                .name()
                .filter(|name| name.text() == word)
                .map(|_| Item::Let(view)),
            Declaration::Test(_) => None,
        })
        .collect()
}

/// The table of Q48 for the nodes of a module's tree, one arm per node kind
/// and part kind: every candidate `part` selects at `item`, in any order.
/// `tests` says whether the module belongs to `@tests`, the one unit whose
/// modules hold tests; `text` is the module's text.
fn select<'a>(
    item: Item<'a>,
    part: &AtomPart<'_>,
    tests: bool,
    text: &'a str,
) -> Vec<Item<'a>> {
    match (item, part) {
        // At a module file a word selects a binding, a reserved word
        // included, since a module introduces no section; a string selects
        // a test.
        (Item::Module(module), AtomPart::Word(word)) => bindings_named(module, word),
        (Item::Module(module), AtomPart::Text(name)) if tests => module
            .declarations()
            .into_iter()
            .filter_map(|declaration| match declaration {
                Declaration::Test(view) => (view.name_value().as_deref()
                    == Some(name.as_str()))
                .then_some(Item::Test(view)),
                _ => None,
            })
            .collect(),
        // At a type or an interface the word `impl` selects its blocks.
        (Item::Type(view), AtomPart::Word("impl")) => {
            vec![Item::Impls(Implementor::Type(view))]
        }
        (Item::Interface(view), AtomPart::Word("impl")) => {
            vec![Item::Impls(Implementor::Interface(view))]
        }
        // At the blocks a string selects the block whose target's canonical
        // text equals it.
        (Item::Impls(owner), AtomPart::Text(name)) => {
            let blocks = match owner {
                Implementor::Type(view) => view.impls(),
                Implementor::Interface(view) => view.impls(),
            };
            blocks
                .into_iter()
                .filter(|block| {
                    block.target().is_some_and(|target| {
                        implementation_name(text, &type_expr_nodes(&target)) == *name
                    })
                })
                .map(Item::Impl)
                .collect()
        }
        // At a declaration, a test, or a block a reserved word selects the
        // section it introduces, and a word the member, case, associated
        // type, or choice of that name, so a section and a recovered member
        // of one name are two candidates.
        (
            Item::Use(_)
            | Item::Type(_)
            | Item::Interface(_)
            | Item::Callable(..)
            | Item::Let(_)
            | Item::Test(_)
            | Item::Impl(_),
            AtomPart::Word(word),
        ) => {
            let mut candidates = Vec::new();
            if let (Some(keyword), Some(construct)) = (
                admitted(item).into_iter().find(|section| section == word),
                item.construct(),
            ) {
                candidates.extend(
                    sections_named(construct, keyword, text)
                        .into_iter()
                        .map(|span| Item::Section(keyword, span)),
                );
            }
            candidates.extend(members_named(item, word));
            candidates
        }
        // Every other pair selects nothing.
        _ => Vec::new(),
    }
}

/// The position or ordinal a value part names: a non-negative integer
/// below 2^64, whatever its suffix.
fn position(value: &DataValue) -> Option<usize> {
    match value {
        DataValue::Integer(literal) => integer(literal),
        _ => None,
    }
}

fn integer(literal: &IntegerLiteral) -> Option<usize> {
    literal
        .body()
        .parse::<u64>()
        .ok()
        .and_then(|value| usize::try_from(value).ok())
}

fn in_module(
    unit: &SourceUnit,
    file: &SourceFile,
    rest: &[AtomPart<'_>],
) -> Result<Slot, SlotRefusal> {
    let source_id = file.source_id();
    let whole = ByteSpan::new(0, file.bytes().len());
    if rest.is_empty() {
        return Ok(Slot {
            path: source_id.to_owned(),
            span: whole,
            kind: SlotKind::Module,
            exists: true,
        });
    }
    let document = parse_source(Some(source_id), file.bytes());
    let text = document.text().unwrap_or_default();
    let module = vibra_syntax::module(&document).ok_or_else(|| {
        SlotRefusal::InvalidInput(format!("`{source_id}` is not a module"))
    })?;
    let tests = unit.kind() == UnitKind::Tests;
    let mut item = Item::Module(module);
    let mut index = 0;
    while let Some(part) = rest.get(index) {
        let mut candidates = select(item, part, tests, text);
        candidates.sort_by_key(|candidate| candidate.span().start());
        index += 1;
        item = match candidates.as_slice() {
            [] => return Err(nothing(source_id, part)),
            [one] => *one,
            // Several candidates: an integer value part after them is the
            // ordinal, any other value part selects nothing, and without one
            // the subject is ambiguous.
            _ => match rest.get(index) {
                Some(ordinal @ AtomPart::Value(value)) => {
                    index += 1;
                    position(value)
                        .and_then(|at| candidates.get(at))
                        .copied()
                        .ok_or_else(|| nothing(source_id, ordinal))?
                }
                _ => {
                    return Err(SlotRefusal::Ambiguous(
                        candidates
                            .iter()
                            .map(|candidate| Candidate {
                                path: source_id.to_owned(),
                                span: candidate.span(),
                            })
                            .collect(),
                    ));
                }
            },
        };
    }
    let kind = item.kind().ok_or_else(|| {
        SlotRefusal::InvalidInput(
            "`impl` names the blocks of an owner; a string part selects one".to_owned(),
        )
    })?;
    Ok(Slot {
        path: source_id.to_owned(),
        span: item.span(),
        kind,
        exists: true,
    })
}

// ---------------------------------------------------------------------------
// Data documents.

/// The bytes of the confined data document at `path`: the root's project
/// file, or the project file of a `@path` dependency the capture read.
fn data_document<'c>(capture: &'c WorkspaceCapture, path: &str) -> Option<&'c [u8]> {
    if let Some(project) = capture.project()
        && project.project().source_id() == path
    {
        return Some(project.bytes());
    }
    capture.snapshot().and_then(|snapshot| {
        snapshot
            .dependency_files()
            .iter()
            .find(|(source_id, _)| source_id == path)
            .map(|(_, bytes)| bytes.as_slice())
    })
}

/// Whether a list of `element` values keys its records: every record it
/// admits requires the field `name`.
fn keyed(element: &DataSlot) -> bool {
    let requires_name = |record: &RecordSchema| {
        record
            .fields()
            .iter()
            .any(|field| field.name() == "name" && field.is_required())
    };
    match element {
        DataSlot::Record(record) => requires_name(record),
        DataSlot::Variant(variant) => {
            !variant.cases().is_empty()
                && variant
                    .cases()
                    .iter()
                    .all(|(_, record)| requires_name(record))
        }
        _ => false,
    }
}

/// Whether the key `key` equals the part `part` under the key's type: a
/// string by its decoded scalars, an atom by its canonical text, an integer
/// by its value when the part has no suffix or the key's.
fn key_equals(key: &TypedValue, part: &AtomPart<'_>) -> bool {
    match (key, part) {
        (TypedValue::Str(key), AtomPart::Text(text)) => key == text,
        (TypedValue::Atom(key), AtomPart::Value(DataValue::Atom(atom))) => key == atom,
        (
            TypedValue::Integer(key, suffix),
            AtomPart::Value(DataValue::Integer(literal)),
        ) => {
            literal.suffix().is_none_or(|written| written == *suffix)
                && literal
                    .body()
                    .parse::<i128>()
                    .is_ok_and(|value| value == *key)
        }
        (TypedValue::Bool(key), AtomPart::Value(DataValue::Bool(value))) => {
            key == value
        }
        (TypedValue::Char(key), AtomPart::Value(DataValue::Character(value))) => {
            key == value
        }
        _ => false,
    }
}

/// The field `word` of the record `node` of schema `record`, when written.
fn field<'n, 's>(
    node: &'n TypedNode,
    record: &'s RecordSchema,
    word: &str,
) -> Option<(&'n TypedNode, &'s DataSlot)> {
    let schema = record.fields().iter().find(|field| field.name() == word)?;
    let typed = node.field(word).filter(|field| !field.is_default())?;
    Some((typed.value(), schema.slot()))
}

/// The table of Q48 for data values, one arm per collection kind and part
/// kind: at a record a word selects a field; at a dict any value or string
/// selects the entry whose key equals it; at a list an integer selects the
/// entry at that position, and at a list whose schema keys its records any
/// other value or string selects the record whose key equals it.
fn data_step<'n, 's>(
    node: &'n TypedNode,
    slot: &'s DataSlot,
    part: &AtomPart<'_>,
) -> Option<(&'n TypedNode, &'s DataSlot)> {
    match (slot, part) {
        (DataSlot::Record(record), AtomPart::Word(word)) => field(node, record, word),
        (DataSlot::Variant(variant), AtomPart::Word(word)) => {
            let tag = node.get(variant.tag())?.as_atom()?;
            let (_, record) = variant.cases().iter().find(|(case, _)| *case == tag)?;
            field(node, record, word)
        }
        (DataSlot::Dict { value, .. }, AtomPart::Text(_) | AtomPart::Value(_)) => node
            .as_entries()?
            .iter()
            .find(|entry| key_equals(entry.key().value(), part))
            .map(|entry| (entry.value(), &**value)),
        (
            DataSlot::List { element, .. },
            AtomPart::Value(DataValue::Integer(literal)),
        ) => {
            let at = integer(literal)?;
            node.as_list()?.get(at).map(|entry| (entry, &**element))
        }
        (DataSlot::List { element, .. }, AtomPart::Text(_) | AtomPart::Value(_))
            if keyed(element) =>
        {
            node.as_list()?
                .iter()
                .find(|entry| {
                    entry
                        .get("name")
                        .is_some_and(|key| key_equals(key.value(), part))
                })
                .map(|entry| (entry, &**element))
        }
        _ => None,
    }
}

/// At the root a string selects the confined data document at that path;
/// the parts after it walk its values by the project schema.
fn resolve_data(
    capture: &WorkspaceCapture,
    path: &str,
    rest: &[AtomPart<'_>],
) -> Result<Slot, SlotRefusal> {
    let bytes = data_document(capture, path).ok_or_else(|| {
        SlotRefusal::InvalidInput(format!("`{path}` is no confined data document"))
    })?;
    if rest.is_empty() {
        return Ok(Slot {
            path: path.to_owned(),
            span: ByteSpan::new(0, bytes.len()),
            kind: SlotKind::DataDocument,
            exists: true,
        });
    }
    let schema = project_schema();
    let decoded = decode(&schema, Some(path), bytes);
    let document = decoded.document().ok_or_else(|| {
        SlotRefusal::InvalidInput(format!("`{path}` does not decode"))
    })?;
    let root = DataSlot::Record(schema.root().clone());
    let mut node = document.root();
    let mut slot = &root;
    for part in rest {
        let (next, next_slot) =
            data_step(node, slot, part).ok_or_else(|| nothing(path, part))?;
        node = next;
        slot = next_slot;
    }
    Ok(Slot {
        path: path.to_owned(),
        span: node.span(),
        kind: SlotKind::DataValue,
        exists: true,
    })
}

#[cfg(test)]
mod tests {
    use vibra_syntax::{IntegerSuffix, TypedValue};

    use super::{Subject, key_equals, parse_subject};

    /// Whether the last part of the atom `text` equals `key`.
    fn equals(key: &TypedValue, text: &str) -> Result<bool, String> {
        match parse_subject(text) {
            Ok(Subject::Atom(parts)) => parts
                .last()
                .map(|part| key_equals(key, part))
                .ok_or_else(|| text.to_owned()),
            other => Err(format!("{text}: {other:?}")),
        }
    }
    /// `V2-TOOL-query-slot-dict-integer-key`, as a host test (no capture
    /// holds a data document whose dict is keyed by an integer): at a dict
    /// every value part is a key compared under the key's type, so `(1u8)`
    /// and `(1)` both select the entry keyed `1u8`, and neither is a
    /// position; another suffix, another value, or a string selects nothing.
    #[test]
    fn an_integer_at_a_dict_is_a_key_under_the_key_type() -> Result<(), String> {
        let key = TypedValue::Integer(1, IntegerSuffix::U8);
        for text in ["@d.counts.(1u8)", "@d.counts.(1)"] {
            assert!(equals(&key, text)?, "{text}");
        }
        for text in [
            "@d.counts.(1i32)",
            "@d.counts.(0)",
            "@d.counts.(2u8)",
            "@d.counts.\"1\"",
            "@d.counts.(@one)",
        ] {
            assert!(!equals(&key, text)?, "{text}");
        }
        Ok(())
    }
}
