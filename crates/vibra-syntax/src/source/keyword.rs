//! The roles of the reserved words in the source grammar.
//!
//! `docs/spec/01-source-language.md`, "Reserved words", lists the words
//! ([`crate::RESERVED_WORDS`]). Every word has exactly one role here, and the
//! lexer, the parser, the formatter, and the tests read these tables:
//!
//! - an opener keyword opens a construct closed by its typed closer
//!   ([`CONSTRUCTS`]);
//! - a section keyword starts a section of the construct it is written in
//!   ([`SECTIONS`], in the canonical order of "Canonical format");
//! - a separator separates the parts of its construct ([`SEPARATORS`]);
//! - an expression word is an ordinary token of an expression
//!   ([`EXPRESSION_WORDS`]).
//!
//! `do` introduces a body. A standalone expression block has its own
//! `block` opener and `endblock` closer.

/// Every opener keyword with its typed closer.
pub const CONSTRUCTS: &[(&str, &str)] = &[
    ("type", "endtype"),
    ("interface", "endinterface"),
    ("impl", "endimpl"),
    ("fn", "endfn"),
    ("proc", "endproc"),
    ("lambda", "endlambda"),
    ("procLambda", "endprocLambda"),
    ("let", "endlet"),
    ("test", "endtest"),
    ("use", "enduse"),
    ("if", "endif"),
    ("match", "endmatch"),
    ("block", "endblock"),
];

/// The openers of the seven top-level forms, in the order of the `top`
/// production.
pub const TOP_LEVEL: &[&str] =
    &["use", "type", "interface", "fn", "proc", "let", "test"];

/// The constructs in which `do` is the body section.
pub const BODY_CONSTRUCTS: &[&str] = &["fn", "proc", "lambda", "procLambda", "test"];

/// The section keywords, in the canonical order of the source chapter's
/// "Canonical format". `as` and `be`, which that list does not name, come
/// last: each is the only reorderable section of its form.
pub const SECTIONS: &[&str] = &[
    "generic",
    "where",
    "invariant",
    "requires",
    "ensures",
    "performs",
    "role",
    "visibility",
    "representation",
    "external",
    "symbol",
    "native",
    "doc",
    "as",
];

/// The separators inside their constructs.
pub const SEPARATORS: &[&str] = &[
    "do",
    "elseif",
    "else",
    "otherwise",
    "case",
    "endcase",
    "endrequires",
    "endensures",
    "endinvariant",
];

/// The reserved words that are ordinary tokens of an expression.
pub const EXPRESSION_WORDS: &[&str] = &["return", "try", "await", "void", "enum"];

/// The reserved type heads of "Grammar": a type expression or type body that
/// begins with one is parsed by that head's own production, never as an
/// applied path. They are identifiers to the lexer and name no declaration.
pub const TYPE_HEADS: &[&str] = &["Fn", "Proc", "Intent", "Intrinsic"];

/// The sections each declaration kind admits, one row per kind, from the
/// grammar's `type-item`, `interface-decl`, `impl`, `fn-decl`, `proc-decl`,
/// `anon-fn`, `anon-proc`, `test`, and `module-let` productions. The
/// structure of a declaration is not a row entry: the body of a `type` (`of`
/// or its `case` list), the signature of a callable (`takes`, `labelled`,
/// `returns`), the `takes` of a `test`, the body `do`, and the `be` of a
/// module value. A section that
/// is not in its kind's row is `@syntax.invalidSection`. A row is named by the
/// kind a tool prints, in camel case: the anonymous `fn` and `proc` are
/// `anonFn` and `anonProc`.
pub const ADMISSIBLE_SECTIONS: &[(&str, &[&str])] = &[
    (
        "type",
        &[
            "generic",
            "where",
            "invariant",
            "role",
            "visibility",
            "representation",
            "doc",
        ],
    ),
    (
        "interface",
        &["generic", "where", "role", "visibility", "doc"],
    ),
    ("impl", &[]),
    (
        "fn",
        &[
            "generic",
            "where",
            "requires",
            "ensures",
            "visibility",
            "external",
            "symbol",
            "native",
            "doc",
        ],
    ),
    (
        "proc",
        &[
            "generic",
            "where",
            "requires",
            "ensures",
            "performs",
            "visibility",
            "external",
            "symbol",
            "doc",
        ],
    ),
    ("anonFn", &["generic", "where", "requires", "ensures"]),
    (
        "anonProc",
        &["generic", "where", "requires", "ensures", "performs"],
    ),
    ("test", &["performs"]),
    ("let", &["visibility", "doc"]),
];

/// The sections of a callable's signature, admitted by every `fn` and
/// `proc`, named or anonymous, in the order of the `signature` production.
pub const SIGNATURE_SECTIONS: &[&str] = &[];

/// The sections a member of an `impl` does not declare: the guards, from the
/// type chapter's "Implementations", because the contract's guards are its
/// guards; and `visibility`, from the source chapter's "`impl`", because it
/// has the access of the interface member it implements.
pub const IMPLEMENTATION_MEMBER_EXCLUDED: &[&str] =
    &["requires", "ensures", "visibility"];

/// The sections a member of an `interface` does not declare: `visibility`,
/// from the source chapter's "`interface`", because a member has the
/// interface's access.
pub const INTERFACE_MEMBER_EXCLUDED: &[&str] = &["visibility"];

/// The sections admissible only in the embedded standard library; elsewhere
/// each is `@syntax.invalidSection`.
pub const STANDARD_LIBRARY_SECTIONS: &[&str] =
    &["role", "external", "symbol", "native"];

/// The closed tag set of each section whose operand is a tag, from the
/// source chapter ("Declarations" and "External definitions"), the type
/// chapter ("Language core and standard library"), and the runtime chapter
/// ("External providers"). Any other operand is `@syntax.invalidForm` over
/// the section.
pub const TAG_SETS: &[(&str, &[&str])] = &[
    ("visibility", &["@public", "@private"]),
    ("representation", &["@public", "@private"]),
    ("external", &["@compiler", "@host"]),
    (
        "role",
        &[
            "@bool",
            "@str",
            "@bytes",
            "@option",
            "@result",
            "@dict",
            "@iter",
            "@equatable",
            "@ordered",
            "@encodable",
        ],
    ),
];

/// The sections declaration kind `kind` admits, or `None` for a kind with no
/// row.
#[must_use]
pub fn admissible_sections(kind: &str) -> Option<&'static [&'static str]> {
    ADMISSIBLE_SECTIONS
        .iter()
        .find(|(row, _)| *row == kind)
        .map(|(_, sections)| *sections)
}

/// The closed tag set of the section `keyword`, when its operand is a tag.
#[must_use]
pub fn tag_set(keyword: &str) -> Option<&'static [&'static str]> {
    TAG_SETS
        .iter()
        .find(|(row, _)| *row == keyword)
        .map(|(_, tags)| *tags)
}

/// The closer of the construct `opener` opens.
#[must_use]
pub fn closer_of(opener: &str) -> Option<&'static str> {
    CONSTRUCTS
        .iter()
        .find(|(word, _)| *word == opener)
        .map(|(_, closer)| *closer)
}

/// `word` itself, when it is an opener keyword.
#[must_use]
pub fn opener_keyword(word: &str) -> Option<&'static str> {
    CONSTRUCTS
        .iter()
        .map(|(opener, _)| *opener)
        .find(|opener| *opener == word)
}

/// The opener of the construct `closer` closes.
#[must_use]
pub fn opener_of(closer: &str) -> Option<&'static str> {
    CONSTRUCTS
        .iter()
        .find(|(_, word)| *word == closer)
        .map(|(opener, _)| *opener)
}

/// Whether `word` is a section keyword.
#[must_use]
pub fn is_section(word: &str) -> bool {
    SECTIONS.contains(&word)
}

/// The position of the section `word` in the canonical order.
#[must_use]
pub fn section_rank(word: &str) -> Option<usize> {
    SECTIONS.iter().position(|section| *section == word)
}
