//! The source grammar's skeleton: constructs, sections, `use`, the top
//! level, and recovery.

use vibra_diagnostics::DiagnosticCode::{
    self, NameReservedDeclaration, SyntaxDuplicateSection, SyntaxInvalidForm,
    SyntaxInvalidSection, SyntaxMissingSeparator, SyntaxUnmatchedDelimiter,
};
use vibra_syntax::source::keyword::{
    BODY_CONSTRUCTS, CONSTRUCTS, EXPRESSION_WORDS, SECTIONS, SEPARATORS, TOP_LEVEL,
};
use vibra_syntax::{
    Declaration, Document, RESERVED_WORDS, SyntaxKind, TokenKind, lex, module,
    parse_source, tree_document,
};

use crate::support::{Random, codes};

fn source(text: &str) -> Document {
    parse_source(None, text.as_bytes())
}

fn diagnostics(text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    codes(source(text).diagnostics())
}

#[test]
fn each_reserved_word_has_exactly_one_role() {
    assert_eq!(RESERVED_WORDS.len(), 40);
    let mut roles: Vec<&str> = CONSTRUCTS
        .iter()
        .flat_map(|(opener, closer)| [*opener, *closer])
        .chain(SEPARATORS.iter().copied())
        .chain(EXPRESSION_WORDS.iter().copied())
        .collect();
    assert_eq!(roles.len(), RESERVED_WORDS.len());
    roles.sort_unstable();
    let mut words = RESERVED_WORDS.to_vec();
    words.sort_unstable();
    assert_eq!(roles, words);
    for word in TOP_LEVEL.iter().chain(BODY_CONSTRUCTS) {
        assert!(
            CONSTRUCTS.iter().any(|(opener, _)| opener == word),
            "{word}"
        );
    }
}

#[test]
fn contextual_sections_are_identifiers_in_operand_positions() {
    for name in SECTIONS {
        assert_eq!(lex(name).tokens[0].kind, TokenKind::Identifier);
        let text = format!(
            "fn {name} {{{name}: Bool}} result: Bool requires {name} ensures result do return {name} endfn"
        );
        assert!(
            diagnostics(&text).is_empty(),
            "{text} {:?}",
            diagnostics(&text)
        );
    }
    assert!(diagnostics("use @a as as enduse").is_empty());
}

#[test]
fn the_lexer_classifies_every_reserved_word() {
    for word in RESERVED_WORDS {
        let lexed = lex(word);
        assert_eq!(lexed.tokens.len(), 1, "{word}");
        assert_eq!(lexed.tokens[0].kind, TokenKind::ReservedWord, "{word}");
    }
}

#[test]
fn every_reserved_word_is_rejected_as_an_identifier() {
    for word in RESERVED_WORDS {
        let text = format!("use @a as {word} enduse");
        let document = source(&text);
        assert!(document.has_errors(), "{text}");
        if *word == "enduse" {
            // The closer closes the `use`; the name is missing.
            assert_eq!(
                codes(document.diagnostics()),
                [
                    (SyntaxInvalidForm, 0, 16),
                    (SyntaxUnmatchedDelimiter, 17, 23)
                ],
                "{text}"
            );
            continue;
        }
        let start = 10;
        assert_eq!(
            codes(document.diagnostics()),
            [(NameReservedDeclaration, start, start + word.len())],
            "{text}"
        );
        let module = module(&document).unwrap();
        let alias = module.uses()[0].alias().unwrap();
        assert_eq!(alias.text(), *word);
        assert!(alias.is_reserved());
    }
}

#[test]
fn use_plain() {
    let document = source("use @std.io");
    assert!(document.diagnostics().is_empty());
    let uses = module(&document).unwrap().uses();
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].locator().unwrap().words().unwrap(), ["std", "io"]);
    assert!(uses[0].alias().is_none());
    assert_eq!(uses[0].name(), Some("io"));
    assert_eq!(
        tree_document(&document).unwrap(),
        "{format = @tree.v2 root = {kind = @source children = [{kind = @use children = [\
         {kind = @reservedWord text = \"use\"} {kind = @whitespace text = \" \"} \
         {kind = @atom text = \"@std.io\"}]}]}}"
    );
}

#[test]
fn positional_import_boundaries() {
    for separator in [" ", "\n", " // import\n"] {
        let text = format!("use @a{separator}use @b as c enduse");
        let doc = source(&text);
        assert!(doc.diagnostics().is_empty());
        let imports = module(&doc).unwrap().uses();
        assert_eq!(imports.len(), 2);
        assert!(imports[0].construct().closer().is_none());
        assert_eq!(imports[0].construct().span().end(), 6);
        assert_eq!(imports[1].name(), Some("c"));
        assert!(imports[1].construct().closer().is_some());
    }
    assert_eq!(
        diagnostics("use @a enduse"),
        [(SyntaxUnmatchedDelimiter, 7, 13)]
    );
    assert_eq!(
        diagnostics("use @a as x"),
        [(SyntaxUnmatchedDelimiter, 0, 3)]
    );
}

#[test]
fn use_alias_and_exact_case() {
    let document = source("use @billing.cents as money enduse");
    assert!(document.diagnostics().is_empty());
    let uses = module(&document).unwrap().uses();
    assert_eq!(uses[0].alias().unwrap().text(), "money");
    assert_eq!(uses[0].name(), Some("money"));
    let document = source("use @Billing.CENTS");
    assert!(document.diagnostics().is_empty());
    let uses = module(&document).unwrap().uses();
    assert_eq!(
        uses[0].locator().unwrap().words().unwrap(),
        ["Billing", "CENTS"]
    );
}

#[test]
fn use_alias_reserved() {
    let document = source("use @billing.cents as await enduse");
    assert_eq!(
        codes(document.diagnostics()),
        [(NameReservedDeclaration, 22, 27)]
    );
    let uses = module(&document).unwrap().uses();
    assert_eq!(uses[0].alias().unwrap().text(), "await");
}

#[test]
fn use_late() {
    let text = "type A = U8\n\nuse @std.io";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 13, 16)]);
    let document = source(text);
    let declarations = module(&document).unwrap().declarations();
    assert!(matches!(declarations[0], Declaration::Type(_)));
    assert!(matches!(declarations[1], Declaration::Use(_)));
    // A use after a use is not late.
    assert!(diagnostics("use @a use @b").is_empty());
}

#[test]
fn as_outside_use() {
    assert_eq!(
        diagnostics("use @std.io as io enduse\nas"),
        [(SyntaxInvalidForm, 25, 27)]
    );
    assert_eq!(
        diagnostics("fn f {} r: I32 as x do return 1i32 endfn"),
        [(SyntaxInvalidForm, 15, 17)]
    );
    assert!(diagnostics("fn f {as: I32} r: I32 do return as endfn").is_empty());
}

#[test]
fn use_missing_locator_string_locator_and_missing_alias() {
    assert_eq!(diagnostics("use enduse"), [(SyntaxInvalidForm, 0, 10)]);
    assert_eq!(
        diagnostics("use \"std.io\" enduse"),
        [(SyntaxInvalidForm, 0, 19)]
    );
    assert_eq!(
        diagnostics("use @std.io as enduse"),
        [(SyntaxInvalidForm, 0, 21)]
    );
    assert_eq!(diagnostics("use as a enduse"), [(SyntaxInvalidForm, 0, 15)]);
}

#[test]
fn use_extra_tokens_repeated_as_and_other_sections() {
    assert_eq!(diagnostics("use @a @b"), [(SyntaxInvalidForm, 7, 9)]);
    assert_eq!(
        diagnostics("use @a as b c enduse"),
        [(SyntaxInvalidForm, 0, 20)]
    );
    assert_eq!(
        diagnostics("use @a if x endif"),
        [(SyntaxInvalidForm, 7, 17)]
    );
    assert_eq!(
        diagnostics("use @a as b as c enduse"),
        [(SyntaxDuplicateSection, 12, 14)]
    );
    assert_eq!(
        diagnostics("use @a as b visibility @public enduse"),
        [(SyntaxInvalidSection, 12, 30)]
    );
}

#[test]
fn top_paren() {
    let document = source("(defn main () void void)");
    assert_eq!(codes(document.diagnostics()), [(SyntaxInvalidForm, 0, 24)]);
    let root = document.root().unwrap();
    assert_eq!(root.children().len(), 1);
    assert_eq!(root.children()[0].kind(), SyntaxKind::Error);
}

#[test]
fn a_run_of_top_level_tokens_is_one_invalid_form_and_keeps_its_constructs_whole() {
    assert_eq!(diagnostics("x y z\nuse @a"), [(SyntaxInvalidForm, 0, 5)]);
    assert_eq!(diagnostics("if c do x endif"), [(SyntaxInvalidForm, 0, 15)]);
    assert_eq!(diagnostics("endfn"), [(SyntaxUnmatchedDelimiter, 0, 5)]);
}

#[test]
fn closer_wrong() {
    let document = source("use @std.io as io endfn");
    assert_eq!(
        codes(document.diagnostics()),
        [
            (SyntaxUnmatchedDelimiter, 0, 3),
            (SyntaxUnmatchedDelimiter, 18, 23)
        ]
    );
    let uses = module(&document).unwrap().uses();
    assert_eq!(uses[0].locator().unwrap().text(), "@std.io");
    let use_node = uses[0].construct().node();
    assert!(
        use_node
            .children()
            .iter()
            .flat_map(|item| item.children())
            .any(|child| child.kind() == SyntaxKind::Error)
    );
    assert_eq!(
        use_node.children().last().unwrap().kind(),
        SyntaxKind::Missing
    );
}

#[test]
fn closer_by_kind() {
    let document = source("fn f {} r: I32 do match x endfn");
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxUnmatchedDelimiter, 26, 31)]
    );
    let unmatched = &document.diagnostics()[0];
    assert_eq!(unmatched.related().len(), 1);
    assert_eq!(unmatched.related()[0].span.start(), 18);
    assert_eq!(unmatched.related()[0].span.end(), 23);
    // A bracket closer resolves by kind through constructs too.
    let document = source("fn f {x: I32 endfn");
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxUnmatchedDelimiter, 13, 18)]
    );
}

#[test]
fn closer_eof() {
    assert_eq!(diagnostics("fn f"), [(SyntaxUnmatchedDelimiter, 0, 2)]);
    // Trailing whitespace stays outside a construct closed as missing.
    assert_eq!(diagnostics("fn f\n\n"), [(SyntaxUnmatchedDelimiter, 0, 2)]);
}

#[test]
fn do_comes_last_and_the_name_comes_first() {
    // A clause word in the body is an identifier.
    assert!(diagnostics("fn f {} r: I32 do return visibility endfn").is_empty());
    assert_eq!(
        diagnostics("fn f do return 1i32 {x: I32} r: I32 endfn"),
        [(SyntaxInvalidForm, 0, 41), (SyntaxInvalidForm, 20, 28)]
    );
    assert_eq!(
        diagnostics("fn {} r: I32 f do return 1i32 endfn"),
        [
            (SyntaxInvalidForm, 0, 12),
            (SyntaxInvalidForm, 13, 29),
            (SyntaxUnmatchedDelimiter, 30, 35)
        ]
    );
    assert_eq!(
        diagnostics("fn {x: I32} r: I32 f do return x endfn"),
        [
            (SyntaxInvalidForm, 0, 18),
            (SyntaxInvalidForm, 19, 32),
            (SyntaxUnmatchedDelimiter, 33, 38)
        ]
    );
    // With no name, the sections before `do` are where the name belongs.
    assert_eq!(
        diagnostics("fn {} r: I32 do return 1i32 endfn"),
        [(SyntaxInvalidForm, 0, 33)]
    );
    // Inside a body, `do` opens a block closed by `enddo`.
    assert!(diagnostics("fn f {} r: I32 do block return x endblock endfn").is_empty());
}

#[test]
fn every_form_is_read_in_its_own_grammar() {
    for text in [
        "type A = U8",
        "interface I",
        "let x: I32 = 1i32",
        "fn f {} r: I32 do return 1i32 endfn",
        "proc p {} r: Void do return void endproc",
        "test \"t\" {} do endtest",
    ] {
        assert!(diagnostics(text).is_empty(), "{text}");
    }
}

#[test]
fn recovery_then_valid() {
    let document = source("use @a\n???\nuse @b");
    assert_eq!(codes(document.diagnostics()), [(SyntaxInvalidForm, 7, 10)]);
    let uses = module(&document).unwrap().uses();
    let locators: Vec<&str> = uses
        .iter()
        .map(|view| view.locator().unwrap().text())
        .collect();
    assert_eq!(locators, ["@a", "@b"]);
}

/// Checks the tree invariant and the diagnostic spans of one source text.
fn check_invariants(text: &str) {
    let document = source(text);
    let root = document.root().expect("valid UTF-8 has a tree");
    let mut at = 0;
    for leaf in root.leaves() {
        assert_eq!(leaf.span().start(), at, "leaves are contiguous in {text:?}");
        assert_eq!(
            leaf.kind() == SyntaxKind::Missing,
            leaf.span().is_empty(),
            "{text:?}"
        );
        at = leaf.span().end();
    }
    assert_eq!(at, text.len(), "the leaves cover {text:?}");
    for diagnostic in document.diagnostics() {
        let span = diagnostic.primary_span();
        assert!(span.end() <= text.len(), "{text:?}");
        if diagnostic.code() != SyntaxMissingSeparator {
            assert!(!span.is_empty(), "{text:?}: {:?}", diagnostic.code());
        }
    }
    let _ = tree_document(&document);
    if let Some(module) = module(&document) {
        for declaration in module.declarations() {
            let _ = declaration.construct().sections();
            if let Declaration::Let(value) = declaration {
                let _ = (value.name(), value.written_type(), value.visibility());
                crate::expr::walk(value.value());
            }
        }
    }
}

#[test]
fn random_keyword_sequences_never_panic_and_keep_every_byte_in_one_leaf() {
    const OTHER: &[&str] = &[
        "f",
        "x",
        "I32",
        "@std.io",
        "\"s\"",
        "1i32",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        ":",
        ".",
        "_",
        "?",
        "// c\n",
        "\"\"\"d\"\"\"",
    ];
    const GAPS: &[&str] = &[" ", "\n", "", "  ", "\r\n"];
    let mut random = Random::new(0x5EC7_10A5);
    for _ in 0..4000 {
        let len = random.below(24);
        let mut text = String::new();
        for _ in 0..len {
            let pick = random.below(RESERVED_WORDS.len() + OTHER.len());
            text.push_str(
                RESERVED_WORDS
                    .get(pick)
                    .copied()
                    .unwrap_or_else(|| OTHER[pick - RESERVED_WORDS.len()]),
            );
            text.push_str(GAPS[random.below(GAPS.len())]);
        }
        check_invariants(&text);
    }
}

#[test]
fn deep_construct_nesting_is_parsed_checked_and_dropped_without_recursion() {
    const DEPTH: usize = 100_000;
    let text = format!(
        "fn f {{}} r: I32 do {}x{} endfn",
        "if c do ".repeat(DEPTH),
        " endif".repeat(DEPTH)
    );
    let document = source(&text);
    assert!(document.diagnostics().is_empty());
    assert!(tree_document(&document).unwrap().len() > DEPTH);
    let open = format!("fn f do {}", "match x ".repeat(DEPTH));
    let recovered = source(&open);
    assert_eq!(recovered.diagnostics().len(), DEPTH + 1);
    drop(recovered);
    drop(document);
}
