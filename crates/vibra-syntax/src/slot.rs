//! The slot of an edit: the parse of new text as exactly the kind of node a
//! slot holds, the composition of the parsed nodes into a document's tree,
//! and the shape the printed document must keep.
//!
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, "Well-formed by
//! construction". [`parse`] reads a text as one node of a [`SlotKind`], or as
//! the items of a container, and consumes the whole text: the text is read
//! inside the smallest host the grammar admits it in (the keyword of a
//! section and its construct around the operand, a container around a
//! member), by the reader's own parser, and every token of the text must lie
//! in the node or items that host yields. A token after the node is
//! `@syntax.invalidForm` at that token; every other fault is the reader's
//! own diagnostic, located in the text.
//!
//! [`compose`] places the parsed nodes in the document's tree: in place of
//! the node or section of a slot, beside the last item of their group in a
//! container, in sorted position in the import block, or as the whole
//! module. The composed document is a tree, built node by node; its text is
//! the texts of its leaves in order, the one lossless text every tree of the
//! reader has. No text is spliced into a document's text.
//!
//! [`same_shape`] is canonical shape equality between the composed tree and
//! the reader's tree of its print: every slot of the one holds the canonical
//! text of the same slot of the other, the placed nodes hold the fragment's
//! canonical text, and every comment stands before the token it preceded.
//! The canonical text is the formatter's, which this crate cannot compute,
//! so the caller hands it in through [`Canonical`].
//!
//! Every walk here is iterative.

use std::collections::BTreeMap;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::cst::{CstNode, SyntaxKind};
use crate::document::{Document, DocumentMode, parse_data, parse_source};
use crate::position::{Owner, rank};
use crate::source::keyword::{
    CONSTRUCTS, SECTIONS, closer_of, is_section, opener_keyword, opener_of,
};
use crate::source::{Construct, is_construct};

/// The kind of node a slot holds, with what the grammar needs to read it:
/// the construct a section belongs to, and the owner of a member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// A whole module: zero or more top-level forms, the empty text
    /// included.
    Module,
    /// One declaration of the construct `opener` (a keyword of
    /// [`CONSTRUCTS`]) declared in `owner`: a top-level form, a member, an
    /// `impl` block, an associated type (`type` in an interface), or a choice
    /// (`type` in an `impl`).
    Declaration {
        /// The opener keyword.
        opener: &'static str,
        /// Where the declaration is declared.
        owner: Owner,
    },
    /// One `case` of a variant type.
    Case,
    /// The operand of the section `keyword` of a construct `construct`.
    Section {
        /// The opener of the construct.
        construct: &'static str,
        /// The section's reserved word, `do` included.
        keyword: &'static str,
    },
    /// Zero or more items of a container: `module`, `type`, `interface`, or
    /// `impl`.
    Items {
        /// The container's kind.
        container: &'static str,
    },
    /// One data value.
    DataValue,
    /// Zero or more entries of a data list or dict, or the fields of a
    /// data record.
    DataItems {
        /// Whether the container is a record.
        record: bool,
    },
    /// A whole data document.
    DataDocument,
    /// One name of a source document: a single identifier token, the name of
    /// a declaration or a name of a path that refers to one.
    Name,
    /// The locator of a `use`: a single atom token.
    Locator,
}

/// The parse of a text as one slot's node or a container's items: the host
/// document the reader read and the run of its nodes the text yields.
#[derive(Debug)]
pub struct Fragment {
    host: Document,
    nodes: Vec<CstNode>,
}

impl Fragment {
    /// The document the text was read in.
    #[must_use]
    pub const fn host(&self) -> &Document {
        &self.host
    }

    /// The nodes the text yields, in order, with the trivia between them;
    /// their spans are into the host's text.
    #[must_use]
    pub fn nodes(&self) -> &[CstNode] {
        &self.nodes
    }

    /// The span of the nodes in the host's text; empty for no node.
    #[must_use]
    pub fn span(&self) -> ByteSpan {
        run_span(&self.nodes, 0)
    }

    fn text(&self) -> &str {
        self.host.text().unwrap_or_default()
    }
}

/// The span from the first of `nodes` to the last, or empty at `at`.
fn run_span(nodes: &[CstNode], at: usize) -> ByteSpan {
    match (nodes.first(), nodes.last()) {
        (Some(first), Some(last)) => {
            ByteSpan::new(first.span().start(), last.span().end())
        }
        _ => ByteSpan::empty_at(at),
    }
}

fn is_trivia(node: &CstNode) -> bool {
    matches!(node.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
}

/// A host of a text: what comes before it, what after it, and the path of
/// node kinds from the root to the node whose children the text yields.
struct Host {
    before: String,
    after: &'static str,
    mode: DocumentMode,
    path: &'static [SyntaxKind],
}

impl Host {
    fn source(
        before: impl Into<String>,
        after: &'static str,
        path: &'static [SyntaxKind],
    ) -> Self {
        Self {
            before: before.into(),
            after,
            mode: DocumentMode::Source,
            path,
        }
    }
}

/// The host a member of `owner` is read in.
fn member_host(owner: Owner) -> Host {
    match owner {
        Owner::Module => Host::source("", "", &[]),
        Owner::Type => {
            Host::source("type Slot = {} do\n", "\nendtype", &[SyntaxKind::TypeDecl])
        }
        Owner::Interface => Host::source(
            "interface Slot do\n",
            "\nendinterface",
            &[SyntaxKind::InterfaceDecl],
        ),
        Owner::Impl => Host::source(
            "type Slot = {} do\nimpl Slot do\n",
            "\nendimpl\nendtype",
            &[SyntaxKind::TypeDecl, SyntaxKind::Impl],
        ),
    }
}

/// The host the operand of the section `keyword` of a `construct` is read
/// in: the construct with every section its grammar requires, and the
/// keyword in its canonical place, followed by the text.
fn section_host(construct: &str, keyword: &str) -> Option<Host> {
    let host = |before: String, after: &'static str, path: &'static [SyntaxKind]| {
        Some(Host::source(before, after, path))
    };
    match construct {
        "fn" | "proc" => {
            let fn_kind = construct == "fn";
            let kind = if fn_kind {
                &[SyntaxKind::FnDecl][..]
            } else {
                &[SyntaxKind::ProcDecl][..]
            };
            let pick = |of_fn: &'static str, of_proc: &'static str| {
                if fn_kind { of_fn } else { of_proc }
            };
            match keyword {
                "signature" => host(
                    format!("{construct} slot "),
                    pick(" do endfn", " do endproc"),
                    kind,
                ),
                "do" => host(
                    format!("{construct} slot {{}} slot: {{}} do "),
                    pick("\nendfn", "\nendproc"),
                    kind,
                ),
                _ => host(
                    format!("{construct} slot {{}} slot: {{}} {keyword} "),
                    pick("\ndo endfn", "\ndo endproc"),
                    kind,
                ),
            }
        }
        "type" => match keyword {
            "=" => host("type Slot = ".to_owned(), "", &[SyntaxKind::TypeDecl]),
            _ => host(
                format!("type Slot = {{}} {keyword} "),
                "\nendtype",
                &[SyntaxKind::TypeDecl],
            ),
        },
        "interface" => host(
            format!("interface Slot {keyword} "),
            "\nendinterface",
            &[SyntaxKind::InterfaceDecl],
        ),
        "let" => match keyword {
            "=" => host("let slot: {} = ".to_owned(), "", &[SyntaxKind::ModuleLet]),
            _ => host(
                format!("let slot: {{}} = {{}} {keyword} "),
                "\nendlet",
                &[SyntaxKind::ModuleLet],
            ),
        },
        "test" => match keyword {
            "do" => host(
                "test \"slot\" {} do ".to_owned(),
                "\nendtest",
                &[SyntaxKind::Test],
            ),
            _ => host(
                format!("test \"slot\" {{}} {keyword} "),
                "\ndo endtest",
                &[SyntaxKind::Test],
            ),
        },
        "use" => host("use @slot as ".to_owned(), "\nenduse", &[SyntaxKind::Use]),
        _ => None,
    }
}

/// The host of a text of `kind`.
fn host_of(kind: SlotKind) -> Option<Host> {
    match kind {
        SlotKind::Module => Some(Host::source("", "", &[])),
        SlotKind::Declaration { owner, .. } => Some(member_host(owner)),
        SlotKind::Case => Some(Host::source(
            "type Slot = enum {\n",
            "\n}",
            &[SyntaxKind::TypeDecl],
        )),
        SlotKind::Section { construct, keyword } => section_host(construct, keyword),
        SlotKind::Items { container } => match container {
            "module" => Some(Host::source("", "", &[])),
            "type" => Some(member_host(Owner::Type)),
            "interface" => Some(member_host(Owner::Interface)),
            "impl" => Some(member_host(Owner::Impl)),
            _ => None,
        },
        SlotKind::DataValue | SlotKind::DataDocument => Some(Host {
            before: String::new(),
            after: "",
            mode: DocumentMode::Data,
            path: &[],
        }),
        SlotKind::Name => {
            Some(Host::source("let ", ": {} = {}", &[SyntaxKind::ModuleLet]))
        }
        SlotKind::Locator => {
            Some(Host::source("use ", " as slot enduse", &[SyntaxKind::Use]))
        }
        SlotKind::DataItems { record } => Some(Host {
            before: if record { "{" } else { "[" }.to_owned(),
            after: if record { "}" } else { "]" },
            mode: DocumentMode::Data,
            path: if record {
                &[SyntaxKind::Record]
            } else {
                &[SyntaxKind::List]
            },
        }),
    }
}

/// The node kinds an item of `container` may be.
fn item_kinds(container: &str) -> &'static [SyntaxKind] {
    match container {
        "module" => &[
            SyntaxKind::Use,
            SyntaxKind::TypeDecl,
            SyntaxKind::InterfaceDecl,
            SyntaxKind::FnDecl,
            SyntaxKind::ProcDecl,
            SyntaxKind::ModuleLet,
            SyntaxKind::Test,
        ],
        "type" => &[
            SyntaxKind::Case,
            SyntaxKind::FnDecl,
            SyntaxKind::ProcDecl,
            SyntaxKind::Impl,
        ],
        "interface" => &[
            SyntaxKind::AssocType,
            SyntaxKind::FnDecl,
            SyntaxKind::ProcDecl,
            SyntaxKind::Impl,
        ],
        "impl" => &[
            SyntaxKind::AssocChoice,
            SyntaxKind::FnDecl,
            SyntaxKind::ProcDecl,
        ],
        _ => &[],
    }
}

/// The node kind of one declaration of `opener` declared in `owner`.
fn declaration_kind(opener: &str, owner: Owner) -> Option<SyntaxKind> {
    Some(match (opener, owner) {
        ("use", Owner::Module) => SyntaxKind::Use,
        ("type", Owner::Module | Owner::Type) => SyntaxKind::TypeDecl,
        ("type", Owner::Interface) => SyntaxKind::AssocType,
        ("type", Owner::Impl) => SyntaxKind::AssocChoice,
        ("interface", Owner::Module) => SyntaxKind::InterfaceDecl,
        ("fn", _) => SyntaxKind::FnDecl,
        ("proc", _) => SyntaxKind::ProcDecl,
        ("let", Owner::Module) => SyntaxKind::ModuleLet,
        ("test", Owner::Module) => SyntaxKind::Test,
        ("impl", Owner::Type | Owner::Interface) => SyntaxKind::Impl,
        _ => return None,
    })
}

/// `@syntax.invalidForm` at `span`, as the fault of a text.
fn fault(span: ByteSpan, message: impl Into<String>) -> Box<Diagnostic> {
    Box::new(invalid_form(span, message))
}

/// `@syntax.invalidForm` at `span`.
fn invalid_form(span: ByteSpan, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(DiagnosticCode::SyntaxInvalidForm, span, message)
}

/// The span `span` of the host, moved into the text, which starts at
/// `offset` and has `length` bytes: clamped to the text, then shifted.
fn into_text(span: ByteSpan, offset: usize, length: usize) -> ByteSpan {
    let clamp = |at: usize| at.saturating_sub(offset).min(length);
    ByteSpan::new(
        clamp(span.start()),
        clamp(span.end()).max(clamp(span.start())),
    )
}

/// `diagnostic` of the host, located in the text.
fn located(diagnostic: &Diagnostic, offset: usize, length: usize) -> Diagnostic {
    let mut moved = Diagnostic::new(
        diagnostic.code(),
        into_text(diagnostic.primary_span(), offset, length),
        diagnostic.message(),
    );
    for related in diagnostic.related() {
        moved = moved.with_related(
            into_text(related.span, offset, length),
            related.message.clone(),
        );
    }
    moved
}

/// Whether `span` of the host lies at least partly in the text `region`.
fn touches(span: ByteSpan, region: ByteSpan) -> bool {
    span.start() < region.end() && region.start() < span.end()
        || span.is_empty()
            && region.start() <= span.start()
            && span.start() <= region.end()
}

/// Whether `kind` is a declaration nested in a construct: a nested construct
/// or a `case`, an item of its owner's list and never part of a section or of
/// the head.
const fn is_nested_declaration(kind: SyntaxKind) -> bool {
    is_construct(kind) || matches!(kind, SyntaxKind::Case)
}

/// Whether `kind` is an item of a declaration's list: a declaration a
/// `type`, an `interface`, or an `impl` holds, an `impl` block, or a `case`.
/// A statement of a body (a `let`, an `if`, a `match`, a `do`) is none.
const fn is_item(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Use
            | SyntaxKind::TypeDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::FnDecl
            | SyntaxKind::ProcDecl
            | SyntaxKind::ModuleLet
            | SyntaxKind::Test
            | SyntaxKind::Impl
            | SyntaxKind::AssocType
            | SyntaxKind::AssocChoice
            | SyntaxKind::Case
    )
}

/// The section word a child of a construct opens: a section keyword or
/// `do` written as a leaf, or the keyword that begins a typed section node.
fn opens_section(node: &CstNode, text: &str) -> Option<&'static str> {
    let first = if node.kind().is_leaf() {
        node
    } else if is_nested_declaration(node.kind()) {
        return None;
    } else {
        node.children().iter().find(|child| !is_trivia(child))?
    };
    if first.kind() == SyntaxKind::Punctuation && first.text(text) == "=" {
        return Some("=");
    }
    if first.kind() != SyntaxKind::ReservedWord
        && (node.kind().is_leaf() || first.kind() != SyntaxKind::Identifier)
    {
        return None;
    }
    let word = first.text(text);
    if word == "do" {
        return Some("do");
    }
    crate::source::keyword::SECTIONS
        .iter()
        .copied()
        .find(|section| *section == word && is_section(section))
}

// ---------------------------------------------------------------------------
// The place of a section.

/// Whether the place `place` lies in a node whose span is `span`. A written
/// node or section lies in every node whose span holds it. An empty place,
/// where an absent section is written, lies only in a node that holds it
/// strictly inside: a place at the boundary between two children lies in
/// their parent and in neither child, so the place after a `case` or a
/// member is its owner's, never that neighbour's.
#[must_use]
pub fn holds_place(span: ByteSpan, place: ByteSpan) -> bool {
    if place.is_empty() {
        span.start() < place.start() && place.start() < span.end()
    } else {
        span.contains_span(place)
    }
}

/// The sections written among `children`, the contents of a construct, in
/// written order, each with its word and span: a section node is its own
/// span; a keyword leaf spans to the end of its operand, the last
/// significant node before the next section or nested declaration, so `do`
/// spans its body. The vector and result form one signature slot.
fn written_sections(children: &[CstNode], text: &str) -> Vec<(&'static str, ByteSpan)> {
    let mut written = Vec::new();
    let mut open: Option<(&'static str, ByteSpan)> = None;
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
            written.push(("signature", child.span()));
            continue;
        }
        if let Some(word) = opens_section(child, text) {
            written.extend(open.take());
            if child.kind().is_leaf() {
                open = Some((word, child.span()));
            } else {
                written.push((word, child.span()));
            }
            continue;
        }
        if is_nested_declaration(child.kind())
            && !(child.kind() == SyntaxKind::Case && matches!(open, Some(("=", _))))
        {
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

/// The canonical rank of a nested declaration among the parts of its
/// construct (01 Canonical format): a `case` stands where `of` stands, since
/// a type's body is `of` or its `case` list; an associated type, a choice, a
/// member, and an `impl` block after every section but `do`.
fn declaration_rank(kind: SyntaxKind) -> usize {
    if kind == SyntaxKind::Case {
        rank("case")
    } else {
        SECTIONS.len()
    }
}

/// The place where the absent section `keyword` of `construct` is written,
/// whose `written` sections are given: after the last written part of the
/// construct (a section or a nested declaration) that precedes the section
/// in canonical order, else after the head (the significant nodes before
/// the first section, signature, or nested declaration), else after the
/// opener. Every such end is the boundary between two children of the
/// construct, so the place is the construct's and no child's
/// ([`holds_place`]).
fn absent_place(
    construct: Construct<'_>,
    keyword: &str,
    text: &str,
    written: &[(&'static str, ByteSpan)],
) -> usize {
    let contents = construct.contents();
    let wanted = rank(keyword);
    let declarations = contents
        .iter()
        .filter(|child| is_nested_declaration(child.kind()))
        .map(|child| (declaration_rank(child.kind()), child.span()));
    let preceding = written
        .iter()
        .map(|(word, span)| (rank(word), *span))
        .chain(declarations)
        .filter(|(part, _)| *part < wanted)
        .map(|(_, span)| span.end())
        .max();
    let head = contents
        .iter()
        .filter(|child| !is_trivia(child))
        .take_while(|child| {
            opens_section(child, text).is_none() && !is_nested_declaration(child.kind())
        })
        .last()
        .map(|node| node.span().end());
    preceding
        .or(head)
        .unwrap_or_else(|| construct.keyword_span().end())
}

/// The spans the section `keyword` selects in `construct` of the document
/// `text`: each written one, in written order, or else the one empty place
/// where the absent section is written. The one function of a section's
/// place: the slot resolver reads a section slot through it, and
/// [`compose`] writes an absent section into the construct whose place it
/// is.
#[must_use]
pub fn section_spans(
    construct: Construct<'_>,
    keyword: &str,
    text: &str,
) -> Vec<ByteSpan> {
    let written = written_sections(construct.contents(), text);
    let selected = written
        .iter()
        .filter(|(word, _)| *word == keyword)
        .map(|(_, span)| *span)
        .collect::<Vec<_>>();
    if !selected.is_empty() {
        return selected;
    }
    vec![ByteSpan::empty_at(absent_place(
        construct, keyword, text, &written,
    ))]
}

/// Parses `text` as exactly one node of `kind`, or as the items of a
/// container, consuming the whole text.
///
/// # Errors
///
/// The syntax diagnostics of the text, with spans into it and no source
/// identity: a fault of the reader (an unterminated string or doc string, an
/// unmatched delimiter, a section where none belongs), or
/// `@syntax.invalidForm` at the first token after the node: a closer, a
/// section keyword, a second declaration or operand. No fault is invalid
/// input.
pub fn parse(kind: SlotKind, text: &str) -> Result<Fragment, Vec<Diagnostic>> {
    // A type accepts both body members and enum entries. Parse an entry
    // inside the braces so the reader sees exactly the same grammar.
    if matches!(kind, SlotKind::Items { container: "type" })
        && let Some(host) = host_of(SlotKind::Case)
        && let Ok(fragment) = parse_in_host(kind, text, host)
    {
        return Ok(fragment);
    }
    let Some(host) = host_of(kind) else {
        return Err(vec![invalid_form(
            ByteSpan::empty_at(0),
            "the grammar has no node of this kind",
        )]);
    };
    parse_in_host(kind, text, host)
}

fn parse_in_host(
    kind: SlotKind,
    text: &str,
    host: Host,
) -> Result<Fragment, Vec<Diagnostic>> {
    let offset = host.before.len();
    let region = ByteSpan::new(offset, offset + text.len());
    let mut bytes = host.before.clone().into_bytes();
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(host.after.as_bytes());
    let document = match host.mode {
        DocumentMode::Source => parse_source(None, &bytes),
        DocumentMode::Data => parse_data(None, &bytes),
    };
    let (Some(source), Some(root)) = (document.text(), document.root()) else {
        // The bytes are the text's and the host's, both UTF-8.
        return Err(vec![invalid_form(
            ByteSpan::empty_at(0),
            "the text is not UTF-8",
        )]);
    };
    // The node whose children the text yields.
    let mut container = root;
    for wanted in host.path {
        let Some(next) = container.children().iter().find(|child| {
            child.kind() == *wanted
                || *wanted == SyntaxKind::List && child.kind() == SyntaxKind::Dict
        }) else {
            return Err(rejected(&document, region, None, offset, text.len()));
        };
        container = next;
    }
    let run = match yielded(kind, root, container, source, region) {
        Ok(run) => run,
        Err(fault) => {
            return Err(rejected(
                &document,
                region,
                Some(*fault),
                offset,
                text.len(),
            ));
        }
    };
    if !document.diagnostics().is_empty() {
        return Err(rejected(&document, region, None, offset, text.len()));
    }
    Ok(Fragment {
        nodes: run.into_iter().cloned().collect(),
        host: document,
    })
}

/// The diagnostics of a rejected text, each located in the text: the token
/// after the node, `fault`, with the reader's diagnostics wholly before it;
/// else the reader's diagnostics the text is part of (a primary or related
/// span in it); else every diagnostic, clamped into it.
fn rejected(
    document: &Document,
    region: ByteSpan,
    fault: Option<Diagnostic>,
    offset: usize,
    length: usize,
) -> Vec<Diagnostic> {
    let all = document.diagnostics();
    let chosen = if let Some(fault) = &fault {
        let before = fault.primary_span().start();
        let mut chosen = all
            .iter()
            .filter(|diagnostic| {
                region.contains_span(diagnostic.primary_span())
                    && diagnostic.primary_span().end() <= before
            })
            .collect::<Vec<_>>();
        chosen.push(fault);
        chosen
    } else {
        let inside = all
            .iter()
            .filter(|diagnostic| {
                touches(diagnostic.primary_span(), region)
                    || diagnostic
                        .related()
                        .iter()
                        .any(|related| touches(related.span, region))
            })
            .collect::<Vec<_>>();
        if inside.is_empty() {
            all.iter().collect()
        } else {
            inside
        }
    };
    let mut located = chosen
        .into_iter()
        .map(|diagnostic| located(diagnostic, offset, length))
        .collect::<Vec<_>>();
    if located.is_empty() {
        located.push(invalid_form(
            ByteSpan::empty_at(0),
            "the text is not one node of the slot's kind",
        ));
    }
    located.sort_by_key(|diagnostic| {
        (
            diagnostic.primary_span().start(),
            diagnostic.primary_span().end(),
            diagnostic.code(),
        )
    });
    located.dedup();
    located
}

/// The run of `container`'s children the text at `region` yields, checked
/// to be what `kind` reads and to hold every token of the text.
fn yielded<'a>(
    kind: SlotKind,
    root: &CstNode,
    container: &'a CstNode,
    text: &str,
    region: ByteSpan,
) -> Result<Vec<&'a CstNode>, Box<Diagnostic>> {
    let children = container.children();
    let run: Vec<&CstNode> = match kind {
        SlotKind::Section {
            keyword: "signature",
            ..
        } => children
            .iter()
            .filter(|child| child.kind() == SyntaxKind::Signature)
            .take(1)
            .collect(),
        SlotKind::Section { keyword, .. } => {
            // From the section's keyword, written just before the text, to the
            // last child the text holds.
            let start = children
                .iter()
                .rposition(|child| {
                    child.span().start() < region.start()
                        && opens_section(child, text) == Some(keyword)
                })
                .ok_or_else(|| {
                    fault(region, "the text is no operand of the section")
                })?;
            // Up to the next section, the closer, an item of the owner's
            // list (a member, an `impl`, or a `case`), or the end of the
            // text; the trivia after the text is the host's. Nothing follows
            // the operand: an item after it is the token after the node.
            let mut run = vec![children.get(start).ok_or_else(|| {
                fault(region, "the text is no operand of the section")
            })?];
            for child in children.iter().skip(start + 1) {
                let closes = child.kind() == SyntaxKind::ReservedWord
                    && opener_of(child.text(text)).is_some();
                if child.span().start() >= region.end()
                    || closes
                    || (is_item(child.kind())
                        && !(keyword == "=" && child.kind() == SyntaxKind::Case))
                    || opens_section(child, text).is_some()
                {
                    break;
                }
                run.push(child);
            }
            while run.len() > 1
                && run.last().is_some_and(|last| {
                    last.kind() == SyntaxKind::Whitespace
                        || is_trivia(last) && last.span().start() >= region.end()
                })
            {
                run.pop();
            }
            if let [section] = run.as_slice()
                && let Some(extra) = section.children().iter().find(|child| {
                    child.kind() == SyntaxKind::Error
                        && child.span().start() > region.start()
                })
            {
                return Err(fault(first_leaf(extra), "a token after the node"));
            }
            // A second operand after a whole one: the reader keeps it as an
            // error node beside the operand.
            if let Some(stray) = run
                .iter()
                .skip(1)
                .skip_while(|child| is_trivia(child))
                .skip(1)
                .find(|child| child.kind() == SyntaxKind::Error)
            {
                return Err(fault(first_leaf(stray), "a token after the node"));
            }
            run
        }
        _ => {
            // The host container's own opener and closer are no item, even
            // when the text wrote the closer.
            let delimiter = |index: usize, child: &CstNode| {
                !std::ptr::eq(container, root)
                    && child.kind().is_leaf()
                    && !is_trivia(child)
                    && (index == 0 || index + 1 == children.len())
            };
            children
                .iter()
                .enumerate()
                .filter(|(index, child)| {
                    !delimiter(*index, child)
                        && touches(child.span(), region)
                        && region.contains_span(child.span())
                })
                .map(|(_, child)| child)
                .collect()
        }
    };
    // Every token of the text lies in the run: the first that does not is
    // the token after the node.
    let covered = match (run.first(), run.last()) {
        (Some(first), Some(last)) => {
            ByteSpan::new(first.span().start(), last.span().end())
        }
        _ => ByteSpan::empty_at(region.start()),
    };
    if let Some(outside) = leaves_in(root, region)
        .into_iter()
        .find(|leaf| !is_trivia(leaf) && !covered.contains_span(leaf.span()))
    {
        return Err(fault(outside.span(), "a token after the node"));
    }
    let items = run
        .iter()
        .copied()
        .filter(|node| !is_trivia(node))
        .collect::<Vec<_>>();
    match kind {
        SlotKind::Declaration { opener, owner } => {
            let wanted = declaration_kind(opener, owner);
            match items.as_slice() {
                [one] if Some(one.kind()) == wanted => {}
                [] => {
                    return Err(fault(region, "the text holds no declaration"));
                }
                [one] => {
                    return Err(fault(
                        first_leaf(one),
                        "the text is a declaration of another kind",
                    ));
                }
                [_, second, ..] => {
                    return Err(fault(
                        first_leaf(second),
                        "the text holds a second declaration",
                    ));
                }
            }
        }
        SlotKind::Case => match items.as_slice() {
            [one] if one.kind() == SyntaxKind::Case => {}
            [] => return Err(fault(region, "the text holds no case")),
            [one] => {
                return Err(fault(first_leaf(one), "the text is not a case"));
            }
            [_, second, ..] => {
                return Err(fault(first_leaf(second), "the text holds a second case"));
            }
        },
        SlotKind::Items { container } => {
            let admitted = item_kinds(container);
            if let Some(stray) =
                items.iter().find(|item| !admitted.contains(&item.kind()))
            {
                return Err(fault(
                    first_leaf(stray),
                    "the text holds a form that is no item of the container",
                ));
            }
        }
        SlotKind::DataValue => match items.as_slice() {
            [_] => {}
            [] => return Err(fault(region, "the text holds no value")),
            [_, second, ..] => {
                return Err(fault(first_leaf(second), "the text holds a second value"));
            }
        },
        SlotKind::Name | SlotKind::Locator => {
            let wanted = if kind == SlotKind::Name {
                SyntaxKind::Identifier
            } else {
                SyntaxKind::Atom
            };
            match items.as_slice() {
                [one] if one.kind() == wanted => {}
                [] => return Err(fault(region, "the text holds no token")),
                [one] => {
                    return Err(fault(
                        first_leaf(one),
                        "the text is a token of another kind",
                    ));
                }
                [_, second, ..] => {
                    return Err(fault(
                        first_leaf(second),
                        "the text holds a second token",
                    ));
                }
            }
        }
        SlotKind::Module
        | SlotKind::Section { .. }
        | SlotKind::DataItems { .. }
        | SlotKind::DataDocument => {}
    }
    Ok(run)
}

/// The span of the first leaf of `node`.
fn first_leaf(node: &CstNode) -> ByteSpan {
    node.leaves()
        .first()
        .map_or(node.span(), |leaf| leaf.span())
}

/// The leaves of `node` that lie in `region`, in order.
fn leaves_in(node: &CstNode, region: ByteSpan) -> Vec<&CstNode> {
    node.leaves()
        .into_iter()
        .filter(|leaf| !leaf.span().is_empty() && region.contains_span(leaf.span()))
        .collect()
}

// ---------------------------------------------------------------------------
// Composition.

/// One change of a document's tree.
#[derive(Clone, Copy, Debug)]
pub enum Change<'f> {
    /// The run of nodes at `span` is replaced by the fragment's nodes; an
    /// empty `span` is an absent section, written at that position.
    Replace {
        /// The run replaced, in the document.
        span: ByteSpan,
        /// The nodes that take its place.
        fragment: &'f Fragment,
    },
    /// The fragment's items are added to the container node at `container`:
    /// a `use` in sorted position in the import block, every other item
    /// after the last item of its group, a data entry at the end.
    Insert {
        /// The container node, in the document.
        container: ByteSpan,
        /// The items.
        fragment: &'f Fragment,
    },
    /// The run of nodes at `span` is removed.
    Remove {
        /// The run removed, in the document.
        span: ByteSpan,
    },
}

/// Why a change does not apply to a tree: a defect of the caller, never of
/// the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeError(String);

impl std::fmt::Display for ComposeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ComposeError {}

/// A composed document and, for each change, the span its nodes occupy in
/// it; `None` for a removal.
#[derive(Debug)]
pub struct Composed {
    document: Document,
    placed: Vec<Option<ByteSpan>>,
}

impl Composed {
    /// The composed document: its tree and the text of its leaves.
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// For each change in order, the span of its nodes in the composed
    /// document; `None` for a removal.
    #[must_use]
    pub fn placed(&self) -> &[Option<ByteSpan>] {
        &self.placed
    }
}

/// One child of a composed node: a node of a source text, a separator the
/// composition adds, or the boundary of a change's nodes.
#[derive(Clone, Copy, Debug)]
enum Item<'a> {
    Node(&'a CstNode, &'a str),
    Separator(&'static str),
    Begin(usize),
    End(usize),
}

/// What happens to the children of one node of the document.
#[derive(Debug, Default)]
struct Plan<'a> {
    /// At a child index: the items inserted before it.
    inserted: BTreeMap<usize, Vec<Item<'a>>>,
    /// A run of child indices replaced (or removed: no items).
    replaced: Vec<(usize, usize, Vec<Item<'a>>)>,
}

/// The node at `path` from `root`.
fn node_at<'a>(root: &'a CstNode, path: &[usize]) -> Option<&'a CstNode> {
    let mut node = root;
    for index in path {
        node = node.children().get(*index)?;
    }
    Some(node)
}

/// The path to the node and the run of its children whose span is exactly
/// `span`, the shallowest such run.
fn run_at(root: &CstNode, span: ByteSpan) -> Option<(Vec<usize>, usize, usize)> {
    let mut path = Vec::new();
    let mut node = root;
    loop {
        let children = node.children();
        let first = children.iter().position(|child| {
            child.span().start() == span.start() && !child.span().is_empty()
                || child.span() == span
        });
        let last = children.iter().rposition(|child| {
            child.span().end() == span.end()
                && (!child.span().is_empty() || child.span() == span)
        });
        if let (Some(first), Some(last)) = (first, last)
            && first <= last
        {
            return Some((path, first, last + 1));
        }
        let (index, child) = children.iter().enumerate().find(|(_, child)| {
            !child.children().is_empty() && child.span().contains_span(span)
        })?;
        path.push(index);
        node = child;
    }
}

/// The path to the node whose span is exactly `span` and has children, or
/// the root for the span of the whole document.
fn node_path(root: &CstNode, span: ByteSpan) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    let mut node = root;
    loop {
        if node.span() == span && !node.kind().is_leaf() {
            return Some(path);
        }
        let (index, child) =
            node.children().iter().enumerate().find(|(_, child)| {
                !child.kind().is_leaf() && child.span().contains_span(span)
            })?;
        path.push(index);
        node = child;
    }
}

/// A positional declaration gains its first clause at its right boundary.
fn owns_section_place(node: &CstNode, place: ByteSpan, text: &str) -> bool {
    holds_place(node.span(), place)
        || (place.is_empty()
            && place.start() == node.span().end()
            && Construct::new(node, text).is_some_and(|form| form.closer().is_none()))
}

/// Where the absent section `keyword` is written at the offset `at` of the
/// tree `root` of `text`: in the innermost construct that holds the place
/// ([`holds_place`]) and whose place of that section it is
/// ([`section_spans`]), in that construct's own children, or in its
/// signature's when `kind` (the kind of the node that holds the section's
/// run in the fragment) is the signature; with the index of the child it
/// goes before.
fn section_place(
    root: &CstNode,
    text: &str,
    at: usize,
    kind: SyntaxKind,
    keyword: &str,
) -> Option<(Vec<usize>, usize)> {
    let place = ByteSpan::empty_at(at);
    let mut found = None;
    let mut path = Vec::new();
    let mut node = root;
    loop {
        if let Some(construct) = Construct::new(node, text)
            && section_spans(construct, keyword, text) == [place]
        {
            found = Some((path.clone(), node));
        }
        let Some((index, child)) =
            node.children().iter().enumerate().find(|(_, child)| {
                !child.kind().is_leaf() && owns_section_place(child, place, text)
            })
        else {
            break;
        };
        path.push(index);
        node = child;
    }
    let (mut path, construct) = found?;
    let node = if construct.kind() == kind {
        construct
    } else {
        let (index, child) = construct
            .children()
            .iter()
            .enumerate()
            .find(|(_, child)| child.kind() == kind)?;
        path.push(index);
        child
    };
    let index = node
        .children()
        .iter()
        .position(|child| child.span().start() >= at)
        .unwrap_or(node.children().len());
    Some((path, index))
}

/// The kind of the node whose children the fragment's nodes are: the
/// declaration or signature of a section's host.
fn fragment_parent(fragment: &Fragment) -> Option<SyntaxKind> {
    let first = fragment.nodes.first()?;
    let mut node = fragment.host.root()?;
    loop {
        if node
            .children()
            .iter()
            .any(|child| child.span() == first.span() && child.kind() == first.kind())
        {
            return Some(node.kind());
        }
        node = node.children().iter().find(|child| {
            !child.kind().is_leaf() && child.span().contains_span(first.span())
        })?;
    }
}

/// The group rank of a child of a container: the head and sections, the
/// cases, the associated types and choices, the members, the `impl`
/// blocks.
fn group(node: &CstNode) -> usize {
    match node.kind() {
        SyntaxKind::Case => 1,
        SyntaxKind::AssocType | SyntaxKind::AssocChoice => 2,
        SyntaxKind::FnDecl | SyntaxKind::ProcDecl => 3,
        SyntaxKind::Impl => 4,
        _ => 0,
    }
}

/// Whether the child at `index` of `children` is a comment written on its
/// own line: one preceded by a line break or by nothing.
fn own_line(children: &[CstNode], index: usize, text: &str) -> bool {
    match index.checked_sub(1).and_then(|before| children.get(before)) {
        None => true,
        Some(before) => {
            before.kind() == SyntaxKind::Whitespace && before.text(text).contains('\n')
        }
    }
}

/// The index after the child at `index` and the comment that ends its line.
fn after_line(children: &[CstNode], index: usize, text: &str) -> usize {
    let mut at = index + 1;
    if let (Some(space), Some(comment)) = (children.get(at), children.get(at + 1))
        && space.kind() == SyntaxKind::Whitespace
        && !space.text(text).contains('\n')
        && comment.kind() == SyntaxKind::Comment
    {
        at += 2;
    } else if children
        .get(at)
        .is_some_and(|next| next.kind() == SyntaxKind::Comment)
    {
        at += 1;
    }
    at
}

/// Whether a whitespace text holds a blank line: two line breaks.
fn holds_blank_line(space: &str) -> bool {
    space.matches('\n').nth(1).is_some()
}

/// The index of the first own-line comment that belongs to the child at
/// `index`: the comments written directly before it, each on its own line
/// with no blank line between it and what follows it. A comment a blank
/// line separates from what follows belongs to no form, the first form of a
/// document included.
fn attached_before(children: &[CstNode], index: usize, text: &str) -> usize {
    let mut at = index;
    while let Some(previous) = at.checked_sub(1) {
        let comment = match children.get(previous) {
            Some(space) if space.kind() == SyntaxKind::Whitespace => {
                if holds_blank_line(space.text(text)) {
                    break;
                }
                previous.checked_sub(1)
            }
            Some(node) if node.kind() == SyntaxKind::Comment => Some(previous),
            _ => None,
        };
        match comment {
            Some(comment)
                if children
                    .get(comment)
                    .is_some_and(|node| node.kind() == SyntaxKind::Comment)
                    && own_line(children, comment, text) =>
            {
                at = comment;
            }
            _ => break,
        }
    }
    at
}

/// Whether the child `child` of `parent` is a form comments can belong to:
/// a top-level form of a module (a `use` included), a member, a `case`, an
/// associated type or choice, or an `impl` block of a construct, a section
/// of a construct, or an entry of a data list, dict, record, or tuple. A
/// statement, an expression, and a token of a form's head are none.
fn owns_comments(parent: &CstNode, child: &CstNode, text: &str) -> bool {
    if is_trivia(child) {
        return false;
    }
    match parent.kind() {
        SyntaxKind::List
        | SyntaxKind::Dict
        | SyntaxKind::Record
        | SyntaxKind::Tuple => child.kind() != SyntaxKind::Punctuation,
        SyntaxKind::Source => is_item(child.kind()),
        kind if is_construct(kind) => {
            is_item(child.kind()) || opens_section(child, text).is_some()
        }
        _ => false,
    }
}

/// The run of the children of `parent` that the forms at `first..end` hold
/// with their comments: an own-line comment belongs to the form that
/// follows it exactly when no blank line stands between them, and the
/// comment that ends a form's last line belongs to it; a comment a blank
/// line separates from what follows belongs to no form and keeps its place
/// (`docs/spec/01-source-language.md`, "Canonical format"). A run that does
/// not start at a form, a token of a head or a statement, holds no comment.
/// This is the one place the attachment is decided: [`compose`] replaces
/// and removes a form's run with its comments, and inserts before a form's
/// comments.
#[must_use]
pub fn form_run(
    parent: &CstNode,
    first: usize,
    end: usize,
    text: &str,
) -> (usize, usize) {
    let children = parent.children();
    let starts_at_form = children
        .get(first)
        .is_some_and(|child| owns_comments(parent, child, text));
    if !starts_at_form || end <= first {
        return (first, end);
    }
    let start = attached_before(children, first, text);
    let stop = after_line(children, end.saturating_sub(1), text).max(end);
    (start, stop)
}

/// The locator text of a `use` node, for its sorted position.
fn locator<'t>(node: &CstNode, text: &'t str) -> &'t str {
    node.children()
        .iter()
        .find(|child| child.kind() == SyntaxKind::Atom)
        .map_or("", |atom| atom.text(text))
}

/// Where in `container` (whose children are `children`) the item `item` of
/// a fragment is inserted.
fn insert_index(
    container: &CstNode,
    item: &CstNode,
    item_text: &str,
    text: &str,
    is_root: bool,
) -> usize {
    let children = container.children();
    if is_root {
        if item.kind() == SyntaxKind::Use {
            let key = locator(item, item_text);
            if let Some(next) = children.iter().position(|child| {
                child.kind() == SyntaxKind::Use && locator(child, text) > key
            }) {
                return attached_before(children, next, text);
            }
            if let Some(last) = children
                .iter()
                .rposition(|child| child.kind() == SyntaxKind::Use)
            {
                return after_line(children, last, text);
            }
            return children
                .iter()
                .position(|child| !is_trivia(child))
                .map_or(children.len(), |first| {
                    attached_before(children, first, text)
                });
        }
        return children
            .iter()
            .rposition(|child| !is_trivia(child))
            .map_or(children.len(), |last| after_line(children, last, text));
    }
    if matches!(
        container.kind(),
        SyntaxKind::List | SyntaxKind::Dict | SyntaxKind::Record
    ) {
        return children.len().saturating_sub(1);
    }
    if item.kind() == SyntaxKind::Case
        && let Some(close) = children
            .iter()
            .position(|n| n.kind() == SyntaxKind::Punctuation && n.text(text) == "}")
    {
        return close;
    }
    // A construct: after the last child of a group up to the item's, before
    // the closer.
    let closer = children.len().saturating_sub(1);
    let rank = group(item);
    children
        .iter()
        .enumerate()
        .take(closer)
        .skip(1)
        .filter(|(_, child)| !is_trivia(child) && group(child) <= rank)
        .map(|(index, _)| index)
        .next_back()
        .map_or(1, |last| after_line(children, last, text).min(closer))
}

/// The place of an absent section: the path of its declaration's node from
/// the root, and the index among that node's children it is written at.
type Place = (Vec<usize>, usize);

/// The items of one absent section with its rank in the canonical order.
type RankedRun<'a> = (usize, Vec<Item<'a>>);

/// Composes `changes` into the tree of `document`, each in its own place,
/// and returns the composed document: a new tree whose text is the texts of
/// its leaves in order.
///
/// # Errors
///
/// A change whose span is no run of the tree, whose container is no node of
/// it, or two changes of one run.
pub fn compose(
    document: &Document,
    changes: &[Change<'_>],
) -> Result<Composed, ComposeError> {
    let (Some(text), Some(root)) = (document.text(), document.root()) else {
        return Err(ComposeError("the document has no tree".to_owned()));
    };
    let mut plans: BTreeMap<Vec<usize>, Plan<'_>> = BTreeMap::new();
    // The absent sections written at one place, each with its rank: placed
    // in canonical order whatever the order of the changes.
    let mut absent: BTreeMap<Place, Vec<RankedRun<'_>>> = BTreeMap::new();
    for (index, change) in changes.iter().enumerate() {
        match *change {
            Change::Replace { span, fragment } if span == root.span() => {
                plans.entry(Vec::new()).or_default().replaced.push((
                    0,
                    root.children().len(),
                    fragment_items(fragment, index),
                ));
            }
            Change::Replace { span, fragment }
                if span.is_empty() && !fragment.nodes.is_empty() =>
            {
                let kind = fragment_parent(fragment).ok_or_else(|| {
                    ComposeError("the fragment's nodes have no parent".to_owned())
                })?;
                let keyword = fragment
                    .nodes
                    .iter()
                    .find(|node| !is_trivia(node))
                    .and_then(|node| opens_section(node, fragment.text()))
                    .ok_or_else(|| {
                        ComposeError("the fragment opens no section".to_owned())
                    })?;
                let (path, at) = section_place(root, text, span.start(), kind, keyword)
                    .ok_or_else(|| {
                        ComposeError(format!(
                            "offset {} is the place of no absent `{keyword}`",
                            span.start()
                        ))
                    })?;
                let items = fragment_items(fragment, index);
                // All clauses inserted into a short form share one closer.
                if let Some(node) = node_at(root, &path)
                    && let Some(form) = Construct::new(node, text)
                    && form.closer().is_none()
                    && let Some(word) = closer_of(form.keyword())
                {
                    let closer = fragment
                        .host
                        .root()
                        .and_then(|root| {
                            root.leaves()
                                .into_iter()
                                .rev()
                                .find(|leaf| leaf.text(fragment.text()) == word)
                        })
                        .ok_or_else(|| {
                            ComposeError(format!("clause host is missing {word}"))
                        })?;
                    let tail = plans
                        .entry(path.clone())
                        .or_default()
                        .inserted
                        .entry(at)
                        .or_default();
                    if tail.is_empty() {
                        tail.push(Item::Node(closer, fragment.text()));
                    }
                }
                absent
                    .entry((path, at))
                    .or_default()
                    .push((rank(keyword), items));
            }
            Change::Replace { span, fragment } => {
                let (path, first, end) = run_at(root, span).ok_or_else(|| {
                    ComposeError(format!(
                        "{}..{} is no run of the tree",
                        span.start(),
                        span.end()
                    ))
                })?;
                let (first, end) = with_comments(root, &path, first, end, text);
                plans.entry(path).or_default().replaced.push((
                    first,
                    end,
                    fragment_items(fragment, index),
                ));
            }
            Change::Remove { span } => {
                let (path, first, end) = if span == root.span() {
                    (Vec::new(), 0, root.children().len())
                } else {
                    let (path, first, end) = run_at(root, span).ok_or_else(|| {
                        ComposeError(format!(
                            "{}..{} is no run of the tree",
                            span.start(),
                            span.end()
                        ))
                    })?;
                    let (first, end) = with_comments(root, &path, first, end, text);
                    (path, first, end)
                };
                // Removing the last labelled clause restores the short form.
                // Keep the closer while another clause or a body remains.
                let end = match node_at(root, &path) {
                    Some(parent)
                        if Construct::new(parent, text)
                            .is_some_and(|form| form.closer().is_some())
                            && parent
                                .children()
                                .get(first..end)
                                .unwrap_or_default()
                                .iter()
                                .any(|n| {
                                    opens_section(n, text).is_some_and(|w| w != "=")
                                })
                            && !parent.children().iter().enumerate().any(
                                |(i, n)| {
                                    !(first..end).contains(&i)
                                        && opens_section(n, text)
                                            .is_some_and(|w| w != "=")
                                },
                            ) =>
                    {
                        parent.children().len()
                    }
                    _ => end,
                };
                plans
                    .entry(path)
                    .or_default()
                    .replaced
                    .push((first, end, Vec::new()));
            }
            Change::Insert {
                container,
                fragment,
            } => {
                let path = if container == root.span() {
                    Vec::new()
                } else {
                    node_path(root, container).ok_or_else(|| {
                        ComposeError(format!(
                            "{}..{} is no node of the tree",
                            container.start(),
                            container.end()
                        ))
                    })?
                };
                let node = node_at(root, &path).ok_or_else(|| {
                    ComposeError("the container is no node".to_owned())
                })?;
                let plan = plans.entry(path.clone()).or_default();
                // The `=` of an empty dict `[=]` marks it empty: the first
                // entries take its place, so the composed dict holds no `=`
                // beside an entry.
                if node.kind() == SyntaxKind::Dict
                    && fragment.nodes.iter().any(|item| !is_trivia(item))
                    && !node
                        .children()
                        .iter()
                        .any(|child| child.kind() == SyntaxKind::Entry)
                    && let Some(equals) = node
                        .children()
                        .iter()
                        .position(|child| child.text(text) == "=")
                    && !plan.replaced.iter().any(|(first, ..)| *first == equals)
                {
                    plan.replaced.push((equals, equals + 1, Vec::new()));
                }
                let items = fragment
                    .nodes
                    .iter()
                    .filter(|node| !is_trivia(node))
                    .collect::<Vec<_>>();
                let mut placed = Vec::new();
                for item in items {
                    let at = insert_index(
                        node,
                        item,
                        fragment.text(),
                        text,
                        path.is_empty(),
                    );
                    placed.push((at, item));
                }
                // One change, one run of items in the place of its first
                // item, when every item goes to one place.
                for (position, (at, item)) in placed.iter().enumerate() {
                    let slot = plan.inserted.entry(*at).or_default();
                    if position == 0 {
                        // After the items another change put here.
                        if !slot.is_empty() {
                            slot.push(Item::Separator("\n"));
                        }
                        slot.push(Item::Begin(index));
                    } else {
                        slot.push(Item::Separator("\n"));
                    }
                    slot.push(Item::Node(item, fragment.text()));
                    if position + 1 == placed.len() {
                        slot.push(Item::End(index));
                    }
                }
                if placed.is_empty() {
                    let at = insert_index(node, node, text, text, path.is_empty());
                    let slot = plan.inserted.entry(at).or_default();
                    slot.push(Item::Begin(index));
                    slot.push(Item::End(index));
                }
            }
        }
    }
    for ((path, at), mut runs) in absent {
        // A stable sort: one rank is one section, which the caller's slots
        // never name twice.
        runs.sort_by_key(|(rank, _)| *rank);
        let slot = plans
            .entry(path)
            .or_default()
            .inserted
            .entry(at)
            .or_default();
        let mut items = Vec::new();
        for (position, (_, run)) in runs.into_iter().enumerate() {
            if position > 0 {
                items.push(Item::Separator("\n"));
            }
            items.extend(run);
        }
        if !slot.is_empty() {
            items.push(Item::Separator("\n"));
        }
        items.append(slot);
        *slot = items;
    }
    build(
        document.mode(),
        document.source_id(),
        root,
        text,
        &plans,
        changes.len(),
    )
}

/// The run `first..end` of the children of the node at `path` with the
/// comments its forms hold ([`form_run`]).
fn with_comments(
    root: &CstNode,
    path: &[usize],
    first: usize,
    end: usize,
    text: &str,
) -> (usize, usize) {
    node_at(root, path)
        .map_or((first, end), |parent| form_run(parent, first, end, text))
}

/// The items of a fragment's nodes, between the boundaries of change
/// `index`.
fn fragment_items(fragment: &Fragment, index: usize) -> Vec<Item<'_>> {
    let text = fragment.text();
    let mut items = vec![Item::Begin(index)];
    items.extend(fragment.nodes.iter().map(|node| Item::Node(node, text)));
    items.push(Item::End(index));
    items
}

/// Whether an item is whitespace, a comment, or a boundary.
fn spacing(item: &Item<'_>, text_of: impl Fn(&CstNode, &str) -> bool) -> Option<bool> {
    match item {
        Item::Node(node, text) => Some(text_of(node, text)),
        Item::Separator(_) => Some(true),
        Item::Begin(_) | Item::End(_) => None,
    }
}

/// The children of the node at `path`: its own, with the plan's changes,
/// and a separator between a changed run and a neighbour with no trivia
/// between them.
fn children_of<'a>(
    node: &'a CstNode,
    text: &'a str,
    plan: Option<&Plan<'a>>,
) -> Vec<Item<'a>> {
    let Some(plan) = plan else {
        return node
            .children()
            .iter()
            .map(|child| Item::Node(child, text))
            .collect();
    };
    let mut items: Vec<Item<'a>> = Vec::new();
    let mut changed = Vec::new();
    let mut index = 0;
    let children = node.children();
    let push_changed =
        |items: &mut Vec<Item<'a>>, run: &[Item<'a>], changed: &mut Vec<usize>| {
            changed.push(items.len());
            items.extend_from_slice(run);
            changed.push(items.len());
        };
    while index <= children.len() {
        if let Some(run) = plan.inserted.get(&index) {
            push_changed(&mut items, run, &mut changed);
        }
        if let Some((_, end, run)) =
            plan.replaced.iter().find(|(first, _, _)| *first == index)
        {
            push_changed(&mut items, run, &mut changed);
            index = (*end).max(index + 1);
            continue;
        }
        if let Some(child) = children.get(index) {
            items.push(Item::Node(child, text));
        }
        index += 1;
    }
    separate(items, &changed)
}

/// `items` with a separator at each boundary of a changed run (the indices
/// in `boundaries`) where neither side is trivia, and with one of two
/// adjacent whitespace items dropped.
fn separate<'a>(items: Vec<Item<'a>>, boundaries: &[usize]) -> Vec<Item<'a>> {
    let is_space = |node: &CstNode, _: &str| node.kind() == SyntaxKind::Whitespace;
    let is_trivia_node = |node: &CstNode, _: &str| is_trivia(node);
    let is_comment = |item: &Item<'_>| matches!(item, Item::Node(node, _) if node.kind() == SyntaxKind::Comment);
    let mut out: Vec<Item<'a>> = Vec::with_capacity(items.len() + boundaries.len());
    for (index, item) in items.iter().enumerate() {
        if boundaries.contains(&index) {
            let left = out.iter().rev().find_map(|item| {
                spacing(item, is_trivia_node).map(|trivia| (trivia, item))
            });
            let right = items
                .iter()
                .skip(index)
                .find(|item| spacing(item, is_trivia_node).is_some());
            let right_trivia = right.and_then(|item| spacing(item, is_trivia_node));
            match (left, right_trivia) {
                (Some((false, _)), Some(false)) => out.push(Item::Separator(" ")),
                (Some((true, left)), Some(false)) if is_comment(left) => {
                    out.push(Item::Separator("\n"));
                }
                (Some((false, _)), Some(true)) if right.is_some_and(is_comment) => {
                    out.push(Item::Separator("\n"));
                }
                _ => {}
            }
        }
        // Two whitespace items in a row: keep the one with a line break.
        if spacing(item, is_space) == Some(true)
            && let Some(previous) = out
                .iter()
                .rposition(|item| spacing(item, |_, _| true).is_some())
            && let Some(before) = out.get(previous)
            && spacing(before, is_space) == Some(true)
        {
            let breaks = |item: &Item<'_>| match item {
                Item::Node(node, text) => node.text(text).contains('\n'),
                Item::Separator(text) => text.contains('\n'),
                Item::Begin(_) | Item::End(_) => false,
            };
            if breaks(item) && !breaks(before) {
                out.remove(previous);
                out.push(*item);
            }
            continue;
        }
        out.push(*item);
    }
    out
}

/// One open node of the composed tree being built.
struct Frame<'a> {
    kind: SyntaxKind,
    items: Vec<Item<'a>>,
    next: usize,
    built: Vec<CstNode>,
    at: usize,
    path: Option<Vec<usize>>,
}

/// Builds the composed tree from the root down, one frame per open node.
fn build(
    mode: DocumentMode,
    source_id: Option<&str>,
    root: &CstNode,
    text: &str,
    plans: &BTreeMap<Vec<usize>, Plan<'_>>,
    changes: usize,
) -> Result<Composed, ComposeError> {
    let mut out = String::with_capacity(text.len());
    let mut placed: Vec<Option<ByteSpan>> = vec![None; changes];
    let mut begins: Vec<Option<usize>> = vec![None; changes];
    let mut stack = vec![Frame {
        kind: root.kind(),
        items: children_of(root, text, plans.get(&Vec::new())),
        next: 0,
        built: Vec::new(),
        at: 0,
        path: Some(Vec::new()),
    }];
    loop {
        let Some(frame) = stack.last_mut() else {
            return Err(ComposeError("the tree has no root".to_owned()));
        };
        let Some(item) = frame.items.get(frame.next).copied() else {
            let Some(done) = stack.pop() else {
                return Err(ComposeError("the tree has no root".to_owned()));
            };
            let node = CstNode::interior(done.kind, done.built, done.at);
            match stack.last_mut() {
                Some(parent) => parent.built.push(node),
                None => {
                    let document = Document::composed(mode, source_id, out, node);
                    return Ok(Composed { document, placed });
                }
            }
            continue;
        };
        frame.next += 1;
        // The index of this child among the node's own children, when the
        // node is the document's and has no plan of its own.
        let child_path = |frame: &Frame<'_>, node: &CstNode| {
            frame.path.as_ref().and_then(|path| {
                let parent = node_at(root, path)?;
                let index = parent
                    .children()
                    .iter()
                    .position(|child| std::ptr::eq(child, node))?;
                let mut path = path.clone();
                path.push(index);
                Some(path)
            })
        };
        match item {
            Item::Begin(change) => {
                if let Some(begin) = begins.get_mut(change) {
                    *begin = Some(out.len());
                }
            }
            Item::End(change) => {
                if let (Some(Some(begin)), Some(slot)) =
                    (begins.get(change), placed.get_mut(change))
                {
                    *slot = Some(ByteSpan::new(*begin, out.len()));
                }
            }
            Item::Separator(separator) => {
                let start = out.len();
                out.push_str(separator);
                frame.built.push(CstNode::leaf(
                    SyntaxKind::Whitespace,
                    ByteSpan::new(start, out.len()),
                ));
            }
            Item::Node(node, source) => {
                if node.kind().is_leaf() {
                    let start = out.len();
                    out.push_str(node.text(source));
                    frame.built.push(CstNode::leaf(
                        node.kind(),
                        ByteSpan::new(start, out.len()),
                    ));
                } else {
                    let path = if std::ptr::eq(source, text) {
                        child_path(frame, node)
                    } else {
                        None
                    };
                    let plan = path.as_ref().and_then(|path| plans.get(path));
                    let items = children_of(node, source, plan);
                    let at = out.len();
                    stack.push(Frame {
                        kind: node.kind(),
                        items,
                        next: 0,
                        built: Vec::new(),
                        at,
                        path,
                    });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Shape.

/// The canonical text of the nodes of one document, as the formatter gives
/// it (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q2).
pub trait Canonical {
    /// The canonical text of the run of tokens at `span`.
    fn text_at(&self, span: ByteSpan) -> String;

    /// For each source token of `node`, its ordinal in the canonical text of
    /// `node`, or `None` for a token the formatter drops.
    fn ordinals(&self, node: &CstNode) -> Vec<(ByteSpan, Option<u64>)>;
}

/// Why a print does not keep the composed tree's shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeError(String);

impl ShapeError {
    /// What differs.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ShapeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ShapeError {}

/// One step of the key of a slot: a top-level form by position, a member
/// of a group by position in the group, or a section by its word.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Form(usize),
    Group(usize, usize),
    Section(&'static str),
}

/// The slots of a document: each keyed slot with its span and canonical
/// text, and each comment with the slot and token it stands before.
struct Shape {
    slots: BTreeMap<Vec<Step>, (ByteSpan, String)>,
    comments: Vec<(Vec<Step>, Option<u64>, String)>,
}

/// Whether `kind` is a declaration a slot key reaches.
const fn keyed(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Use
            | SyntaxKind::TypeDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::FnDecl
            | SyntaxKind::ProcDecl
            | SyntaxKind::ModuleLet
            | SyntaxKind::Test
            | SyntaxKind::Impl
            | SyntaxKind::AssocType
            | SyntaxKind::AssocChoice
            | SyntaxKind::Case
    )
}

/// The sections written in the declaration `node`, each with its word and
/// span: a typed section node, or a keyword and its operand up to the next
/// section, nested declaration, or closer; the signature's parts each a
/// section.
fn sections(node: &CstNode, text: &str) -> Vec<(&'static str, ByteSpan)> {
    let children = node.children();
    let opener = children
        .first()
        .map(|first| first.text(text))
        .unwrap_or_default();
    let closer = opener_keyword(opener).and_then(closer_of);
    let end = match children.last() {
        Some(last) if closer.is_some_and(|closer| last.text(text) == closer) => {
            children.len() - 1
        }
        _ => children.len(),
    };
    let mut written = Vec::new();
    let mut open: Option<(&'static str, ByteSpan)> = None;
    let mut levels = vec![children.get(1..end).unwrap_or_default().iter()];
    while let Some(level) = levels.last_mut() {
        let Some(child) = level.next() else {
            levels.pop();
            continue;
        };
        if is_trivia(child) {
            continue;
        }
        if child.kind() == SyntaxKind::Signature {
            written.extend(open.take());
            written.push(("signature", child.span()));
            continue;
        }
        if let Some(word) = opens_section(child, text) {
            written.extend(open.take());
            if child.kind().is_leaf() {
                open = Some((word, child.span()));
            } else {
                written.push((word, child.span()));
            }
            continue;
        }
        if keyed(child.kind()) {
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

/// The shape of `document` under the canonical texts `canonical`.
fn shape(document: &Document, canonical: &dyn Canonical) -> Option<Shape> {
    let text = document.text()?;
    let root = document.root()?;
    let mut slots = BTreeMap::new();
    let mut declarations: Vec<(Vec<Step>, &CstNode)> = Vec::new();
    slots.insert(Vec::new(), (root.span(), canonical.text_at(root.span())));
    declarations.push((Vec::new(), root));
    let mut work = vec![(Vec::new(), root)];
    while let Some((key, node)) = work.pop() {
        let mut forms = 0;
        let mut groups = [0usize; 5];
        for child in node.children().iter().filter(|child| keyed(child.kind())) {
            let step = if std::ptr::eq(node, root) {
                forms += 1;
                Step::Form(forms - 1)
            } else {
                let rank = group(child);
                let count = groups.get_mut(rank)?;
                *count += 1;
                Step::Group(rank, *count - 1)
            };
            let mut child_key = key.clone();
            child_key.push(step);
            slots.insert(
                child_key.clone(),
                (child.span(), canonical.text_at(child.span())),
            );
            for (word, span) in sections(child, text) {
                let mut section_key = child_key.clone();
                section_key.push(Step::Section(word));
                slots.insert(section_key, (span, canonical.text_at(span)));
            }
            declarations.push((child_key.clone(), child));
            work.push((child_key, child));
        }
    }
    let mut comments = Vec::new();
    for leaf in root.leaves() {
        if leaf.kind() != SyntaxKind::Comment {
            continue;
        }
        let Some((key, owner)) = declarations
            .iter()
            .filter(|(_, node)| node.span().contains_span(leaf.span()))
            .min_by_key(|(_, node)| node.span().len())
        else {
            continue;
        };
        let next = canonical
            .ordinals(owner)
            .into_iter()
            .filter(|(span, _)| span.start() >= leaf.span().end())
            .find_map(|(_, ordinal)| ordinal);
        comments.push((key.clone(), next, leaf.text(text).trim_end().to_owned()));
    }
    comments.sort();
    Some(Shape { slots, comments })
}

/// Canonical shape equality (Q1): the reader's tree of the print `printed`
/// against the composed tree `composed`. Every slot of either (every
/// declaration and every written section, keyed by position among the
/// forms or in its group, and by word) has one canonical text in both, a
/// slot one lacks counting as the empty text, as the formatter drops an
/// empty section; each `placed` span of the composed tree holds the
/// canonical text it is paired with, the fragment's; and every comment of
/// the composed tree stands in the print before the token of the same slot
/// it preceded. Tokens are not compared.
///
/// # Errors
///
/// The first slot, placed span, or comment that differs.
pub fn same_shape(
    composed: &Document,
    printed: &Document,
    placed: &[(ByteSpan, String)],
    composed_canonical: &dyn Canonical,
    printed_canonical: &dyn Canonical,
) -> Result<(), ShapeError> {
    let before = shape(composed, composed_canonical)
        .ok_or_else(|| ShapeError("the composed document has no tree".to_owned()))?;
    let after = shape(printed, printed_canonical)
        .ok_or_else(|| ShapeError("the print has no tree".to_owned()))?;
    for (span, expected) in placed {
        let held = composed_canonical.text_at(*span);
        if &held != expected {
            return Err(ShapeError(format!(
                "the slot holds `{held}`, not the fragment's `{expected}`"
            )));
        }
    }
    let keys = before
        .slots
        .keys()
        .chain(after.slots.keys())
        .collect::<std::collections::BTreeSet<_>>();
    for key in keys {
        let left = before.slots.get(key).map_or("", |(_, text)| text.as_str());
        let right = after.slots.get(key).map_or("", |(_, text)| text.as_str());
        if left != right {
            return Err(ShapeError(format!(
                "a slot holds `{left}` in the composed tree and `{right}` in the print"
            )));
        }
    }
    if before.comments != after.comments {
        return Err(ShapeError(
            "a comment does not stand before the form it preceded".to_owned(),
        ));
    }
    Ok(())
}

/// The canonical text of a data document: its tokens, the comments and
/// layout dropped, one space between two; a data document has no
/// canonical form of the formatter's, and its formatter keeps every token.
#[derive(Clone, Copy, Debug)]
pub struct DataTokens<'a>(pub &'a Document);

impl Canonical for DataTokens<'_> {
    fn text_at(&self, span: ByteSpan) -> String {
        let (Some(text), Some(root)) = (self.0.text(), self.0.root()) else {
            return String::new();
        };
        root.leaves()
            .into_iter()
            .filter(|leaf| {
                !is_trivia(leaf)
                    && span.contains_span(leaf.span())
                    && !leaf.span().is_empty()
            })
            .map(|leaf| leaf.text(text))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn ordinals(&self, node: &CstNode) -> Vec<(ByteSpan, Option<u64>)> {
        let mut ordinal = 0u64;
        node.leaves()
            .into_iter()
            .filter(|leaf| !is_trivia(leaf))
            .map(|leaf| {
                ordinal += 1;
                (leaf.span(), Some(ordinal - 1))
            })
            .collect()
    }
}

/// The construct that encloses the node or section at `span` of
/// `document`: the innermost declaration whose span holds it and is not it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enclosing {
    /// The construct's opener keyword.
    pub opener: &'static str,
    /// The owner of the construct.
    pub owner: Owner,
}

/// The innermost declaration of `document` that holds `span` and is not
/// the node at it, with that declaration's owner; `None` at the top level.
/// An empty span, the place of an absent section, is held as
/// [`holds_place`] says: by the construct whose place it is, never by a
/// neighbour that ends or starts there.
#[must_use]
pub fn enclosing(document: &Document, span: ByteSpan) -> Option<Enclosing> {
    let text = document.text()?;
    let mut node = document.root()?;
    let mut chain: Vec<&CstNode> = Vec::new();
    loop {
        let next = node.children().iter().find(|child| {
            !child.kind().is_leaf()
                && child.span() != span
                && owns_section_place(child, span, text)
        });
        match next {
            Some(child) => {
                if keyed(child.kind()) {
                    chain.push(child);
                }
                node = child;
            }
            None => break,
        }
    }
    let inner = chain.pop()?;
    let opener_of = |node: &CstNode| {
        node.children()
            .first()
            .map(|first| first.text(text))
            .and_then(|word| {
                CONSTRUCTS
                    .iter()
                    .map(|(opener, _)| *opener)
                    .find(|opener| *opener == word)
            })
    };
    let opener = if inner.kind() == SyntaxKind::Case {
        "case"
    } else {
        opener_of(inner)?
    };
    let owner = match chain.last().map(|outer| outer.kind()) {
        Some(SyntaxKind::TypeDecl) => Owner::Type,
        Some(SyntaxKind::InterfaceDecl) => Owner::Interface,
        Some(SyntaxKind::Impl) => Owner::Impl,
        _ => Owner::Module,
    };
    Some(Enclosing { opener, owner })
}
