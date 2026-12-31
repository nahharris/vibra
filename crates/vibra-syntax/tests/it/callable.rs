//! The callable grammar: `fn` and `proc` declarations, members, and
//! anonymous expressions, their signatures, guards, and provider sections,
//! and `test`.

use vibra_diagnostics::DiagnosticCode::{
    self, NameReservedDeclaration, NameReservedLabel, SyntaxDuplicateSection,
    SyntaxInvalidForm, SyntaxInvalidSection, SyntaxUnmatchedDelimiter,
};
use vibra_syntax::source::{
    Callable, CallableKind, Declaration, ExprForm, Primary, SourceOptions, Statement,
    Test,
};
use vibra_syntax::{
    CstNode, Document, SyntaxKind, module, parse_source, parse_source_with,
};

use crate::support::codes;

fn source(text: &str) -> Document {
    parse_source(None, text.as_bytes())
}

fn library(text: &str) -> Document {
    parse_source_with(
        None,
        text.as_bytes(),
        SourceOptions {
            standard_library: true,
        },
    )
}

fn diagnostics(text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    codes(source(text).diagnostics())
}

fn library_diagnostics(text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    codes(library(text).diagnostics())
}

/// The span of the first occurrence of `part` in `text`.
fn at(text: &str, part: &str) -> (usize, usize) {
    let start = text.find(part).unwrap();
    (start, start + part.len())
}

/// The top-level `fn` and `proc` declarations of a document.
fn callables(document: &Document) -> Vec<Callable<'_>> {
    module(document)
        .unwrap()
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Fn(view) | Declaration::Proc(view) => Some(view),
            _ => None,
        })
        .collect()
}

fn tests(document: &Document) -> Vec<Test<'_>> {
    module(document)
        .unwrap()
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Test(view) => Some(view),
            _ => None,
        })
        .collect()
}

/// The node kinds of a tree, leaves as their text, trivia as `_`.
fn outline(node: &CstNode, text: &str) -> String {
    if node.kind().is_leaf() {
        return match node.kind() {
            SyntaxKind::Whitespace | SyntaxKind::Comment => "_".to_owned(),
            SyntaxKind::Missing => "?".to_owned(),
            _ => node.text(text).to_owned(),
        };
    }
    let kind = node
        .kind()
        .tree_kind()
        .unwrap_or("group")
        .trim_start_matches('@');
    let children: Vec<String> = node
        .children()
        .iter()
        .map(|child| outline(child, text))
        .collect();
    format!("({kind} {})", children.join(" "))
}

fn tree(text: &str) -> String {
    let document = source(text);
    outline(document.root().unwrap(), text)
}

#[test]
fn greet() {
    let text = "fn greet\n  {name: Str} greeting: Str\n  visibility @public\n  do\n    return (Str.concat \"hello, \" name)\nendfn\n";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        tree(text),
        "(source (fnDecl fn _ greet _ (signature (params { (path name) : _ (path Str) }) _ greeting : _ (path Str)) _ (visibility visibility _ @public) _ do _ (body return _ (postfix (group ( (postfix Str . concat) _ (postfix \"hello, \") _ (postfix name) )))) _ endfn) _)"
    );
    let view = callables(&document)[0];
    assert_eq!(view.kind(), CallableKind::Fn);
    assert!(!view.is_anonymous());
    assert_eq!(view.name().unwrap().text(), "greet");
    let takes = view.takes();
    assert_eq!(takes.len(), 1);
    let (result, result_type) = view.result().unwrap();
    assert_eq!(result.text(), "greeting");
    assert_eq!(result_type.span(), {
        let start = text.find("Str\n  visibility").unwrap();
        vibra_diagnostics::ByteSpan::new(start, start + 3)
    });
    assert_eq!(view.visibility().unwrap().tag().unwrap().text(), "@public");
    assert_eq!(view.body().unwrap().statements().len(), 1);
}

#[test]
fn section_order_and_one_line() {
    for text in [
        "fn next {value: I32} r: I32 do return (I32.add value 1i32) endfn",
        "fn f {x: I32} r: I32 do return x endfn",
        "fn f {} r: I32 do return 1i32 endfn",
    ] {
        assert!(diagnostics(text).is_empty(), "{text}");
    }
    let text = "fn f {x: I32} r: I32 do return x endfn";
    let document = source(text);
    let view = callables(&document)[0];
    assert_eq!(view.signatures().len(), 1);
    assert_eq!(view.takes().len(), 1);
    assert_eq!(view.result().unwrap().0.text(), "r");
    for invalid in [
        "fn f {x: I32} visibility @public r: I32 do return x endfn",
        "fn f {x: I32 = 1i32 y: I32} r: I32 do return x endfn",
        "fn f {_ : I32 = 1i32} r: I32 do return 1i32 endfn",
        "fn f takes {x: I32} returns r: I32 do return x endfn",
    ] {
        assert!(!diagnostics(invalid).is_empty(), "{invalid}");
    }
}

#[test]
fn labelled_and_guards() {
    let text = "fn splitCents\n  {total: Cents parts: I32 roundUp: Bool = false} shares: (Result (List Cents) SplitError)\n  requires (Ordered.greaterOrEqual parts 1i32)\n    else (Result.err error = (SplitError.noParts)) endrequires\n  do\n    return (Result.ok value = (divide total parts roundUp = roundUp))\nendfn\n";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = callables(&document)[0];
    assert_eq!(view.takes().len(), 2);
    let labelled = view.labelled();
    assert_eq!(labelled.len(), 1);
    assert_eq!(labelled[0].0.text(), "roundUp");
    let ExprForm::Postfix(default) = labelled[0].2.form() else {
        panic!("the default is a postfix form");
    };
    assert_eq!(default.dotted().as_deref(), Some("false"));
    let guard = view.requires().unwrap();
    assert_eq!(guard.keyword(), "requires");
    assert!(guard.predicate().is_some());
    assert!(guard.consequence().is_some());
    assert!(view.ensures().is_none());
    // `ensures` reads the same way, and an anonymous `fn` in a guard
    // operand belongs to the operand.
    let text = "fn f {x: I32} r: I32 ensures lambda {v: I32} ok: Bool do return true endlambda else 0i32 endensures do return x endfn";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = callables(&document)[0];
    let guard = view.ensures().unwrap();
    let ExprForm::Postfix(predicate) = guard.predicate().unwrap().form() else {
        panic!("the predicate is a postfix form");
    };
    assert!(matches!(predicate.primary(), Some(Primary::Callable(_))));
    assert!(guard.consequence().is_some());
}

#[test]
fn a_do_that_starts_a_guard_operand_is_a_block() {
    // A `do` where a guard's expression is expected opens a block; only a
    // `do` at a section boundary opens the body.
    for text in [
        "fn f {} r: Void requires block true endblock do return void endfn",
        "fn f {} r: Void ensures block true endblock do return void endfn",
        "proc p {} r: Void requires block true endblock do return void endproc",
        "let g: (Fn {} Void) = lambda {} r: Void requires block true endblock do return void endlambda",
    ] {
        let document = source(text);
        assert!(document.diagnostics().is_empty(), "{text}");
    }
    let text = "fn f {} r: Void requires block true endblock do return void endfn";
    let document = source(text);
    let view = callables(&document)[0];
    let guard = view.requires().unwrap();
    let ExprForm::Postfix(predicate) = guard.predicate().unwrap().form() else {
        panic!("the predicate is a postfix form");
    };
    assert!(matches!(predicate.primary(), Some(Primary::Do(_))));
    assert!(guard.consequence().is_none());
    assert!(view.body().is_some());
    // A block in the guard's `else`, and blocks in both operands.
    for text in [
        "fn f {} r: Void requires ready else block false endblock endrequires do return void endfn",
        "fn f {} r: Void requires block true endblock else block false endblock endrequires do return void endfn",
        "fn f {} r: Void requires try block true endblock do return void endfn",
    ] {
        let document = source(text);
        assert!(document.diagnostics().is_empty(), "{text}");
        let view = callables(&document)[0];
        let guard = view.requires().unwrap();
        assert!(guard.predicate().is_some(), "{text}");
        assert!(view.body().is_some(), "{text}");
    }
    let text = "fn f {} r: Void requires ready else block false endblock endrequires do return void endfn";
    let document = source(text);
    let guard = callables(&document)[0].requires().unwrap();
    let ExprForm::Postfix(consequence) = guard.consequence().unwrap().form() else {
        panic!("the consequence is a postfix form");
    };
    assert!(matches!(consequence.primary(), Some(Primary::Do(_))));
}

#[test]
fn the_signature_is_required_and_the_names_are_kept() {
    let text = "fn f takes {x: I32} do return x endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 37)]);
    let text = "fn f returns : I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 39)]);
    let text = "fn f takes x {} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, text.len())]);
    // A brace that breaks its entry rule is invalid over the brace.
    let text = "fn f {x} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 5, 8)]);
    let text = "fn f {x: I32 =} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 5, 15)]);
    // A reserved word is recovered as the label, the binder, the result
    // name, the declaration name, and a type parameter.
    let text = "fn f {type: Bool = false} r: Bool do return false endfn";
    assert_eq!(diagnostics(text), [(NameReservedLabel, 6, 10)]);
    let text = "fn f {return: I32} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, 6, 12)]);
    let text = "fn f {} return: I32 do return 1i32 endfn";
    let document = source(text);
    assert_eq!(
        codes(document.diagnostics()),
        [(NameReservedDeclaration, 8, 14)]
    );
    assert_eq!(callables(&document)[0].result().unwrap().0.text(), "return");
    let text = "fn try {} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, 3, 6)]);
    let text = "fn Fn {} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, 3, 5)]);
    let text = "fn f {} r: I32 generic {try} do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, 24, 27)]);
}

#[test]
fn generic_and_pattern_parameters() {
    let text = "fn first {items: (List T)} head: (Option T) generic {T} visibility @public do return (items 0u64) endfn";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = callables(&document)[0];
    let params: Vec<&str> = view.params().iter().map(|param| param.text()).collect();
    assert_eq!(params, ["T"]);
    let text = "fn f {{a b}: {I32 I32}} r: I32 do return a endfn";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let takes = callables(&document)[0].takes();
    assert_eq!(takes.len(), 1);
    assert_eq!(takes[0].0.node().kind(), SyntaxKind::Brace);
    assert_eq!(
        diagnostics("fn f {} r: I32 generic {} do return 1i32 endfn"),
        [(SyntaxInvalidForm, 15, 25)]
    );
}

#[test]
fn sections_a_form_does_not_admit() {
    let text = "fn f {} r: I32 performs {X} do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, 15, 27)]);
    let text = "proc p {} r: Void native \"x\" do return void endproc";
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, 18, 28)]);
    for section in ["invariant ready", "role @bool", "representation @public"] {
        let text = format!("fn f {{}} r: I32 {section} do return 1i32 endfn");
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidSection, 15, 15 + section.len())],
            "{text}"
        );
    }
    // A repeated guard is reported at the repeat.
    let text = "fn f {x: I32} r: I32 ensures a ensures b do return x endfn";
    assert_eq!(diagnostics(text), [(SyntaxDuplicateSection, 31, 38)]);
    // A guard is one expression and an optional `else` expression.
    let text = "fn f {} r: I32 requires visibility @public do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 15, 42)]);
    let text = "fn f {} r: I32 requires a b do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 15, 27)]);
    let text = "fn f {} r: I32 requires a else endrequires visibility @public do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 15, 42)]);
    // The body marker cannot supply a missing guard expression.
    for guard in ["requires", "requires a else"] {
        let text = format!("fn f {{}} r: I32 {guard} do return 1i32 endfn");
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidForm, 15, 15 + guard.len())],
            "{text}"
        );
    }
}

#[test]
fn external_definitions() {
    let text = "fn addChecked {left: I32 right: I32} sum: (Result I32 ArithmeticError) external @compiler symbol \"i32.addChecked\" endfn";
    let document = library(text);
    assert!(document.diagnostics().is_empty());
    let view = callables(&document)[0];
    assert_eq!(view.external().unwrap().tag().unwrap().text(), "@compiler");
    assert_eq!(
        view.symbol().unwrap().value().as_deref(),
        Some("i32.addChecked")
    );
    assert!(view.body().is_none());
    let bad = text.replace("@compiler", "@vendor");
    let (start, end) = at(&bad, "external @vendor");
    assert_eq!(library_diagnostics(&bad), [(SyntaxInvalidForm, start, end)]);
    let with_body = text.replace(" endfn", " do return 1i32 endfn");
    assert_eq!(
        library_diagnostics(&with_body),
        [(SyntaxInvalidForm, 0, with_body.len())]
    );
    let without_symbol = "fn f {} r: I32 external @compiler endfn";
    assert_eq!(
        library_diagnostics(without_symbol),
        [(SyntaxInvalidForm, 0, without_symbol.len())]
    );
    let without_external = "fn f {} r: I32 symbol \"s\" do return 1i32 endfn";
    assert_eq!(
        library_diagnostics(without_external),
        [(SyntaxInvalidForm, 0, without_external.len())]
    );
    let native = "fn f {} r: I32 native \"n\" do return 1i32 endfn";
    let document = library(native);
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        callables(&document)[0].native().unwrap().string(),
        Some("\"n\"")
    );
    let host = "proc p {} r: Void external @host symbol \"h\" endproc";
    assert!(library_diagnostics(host).is_empty());
    // Outside the standard library, an external declaration is reported
    // once, at `external`; `native` and a lone `symbol` at the section.
    let text = "fn f {} r: I32 external @compiler symbol \"x\" endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, 15, 33)]);
    assert_eq!(diagnostics(native), [(SyntaxInvalidSection, 15, 25)]);
    assert_eq!(
        diagnostics(without_external),
        [(SyntaxInvalidSection, 15, 25)]
    );
}

#[test]
fn a_body_is_required_unless_abstract_or_external() {
    assert_eq!(diagnostics("fn f {} r: I32"), [(SyntaxInvalidForm, 0, 14)]);
    assert_eq!(
        diagnostics("proc p {} r: Void"),
        [(SyntaxInvalidForm, 0, 17)]
    );
    // An empty body is grammatical.
    assert!(
        diagnostics("interface I do fn f {v: Self} r: Str do endfn endinterface")
            .is_empty()
    );
    assert!(diagnostics("fn f {} r: I32 do endfn").is_empty());
    let text =
        "type A = U8\n  do impl P\n    do fn f {v: Self} r: U8\n  endimpl\nendtype";
    let (start, end) = at(text, "fn f {v: Self} r: U8");
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, start, end)]);
}

#[test]
fn members_and_implementation_members() {
    let text = "type User = {name: Str id: UserId}\n  do fn nameLength\n    {user: Self} length: U64\n    do\n      return (Str.length user.name)\n  endfn\n  impl Printable\n    do fn render\n      {value: Self} text: Str\n      do\n        return value.name\n    endfn\n  endimpl\nendtype\n";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let declaration = module(&document).unwrap().declarations()[0];
    let Declaration::Type(view) = declaration else {
        panic!("a type");
    };
    let members = view.members();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].name().unwrap().text(), "nameLength");
    let impls = view.impls();
    let members = impls[0].members();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].name().unwrap().text(), "render");
    // A member of an `impl` declares no guard.
    let text = "type A = U8\n  do impl P\n    do fn f {v: Self} r: U8 requires true do return 1u8 endfn\n  endimpl\nendtype";
    let (start, end) = at(text, "requires true");
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, start, end)]);
    let text = "type A = U8\n  do impl P\n    do fn f {v: Self} r: U8 ensures true do return 1u8 endfn\n  endimpl\nendtype";
    let (start, end) = at(text, "ensures true");
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, start, end)]);
    let text = "type A = U8\n  do impl P\n    do fn f {v: Self} r: U8 invariant true do return 1u8 endfn\n  endimpl\nendtype";
    let (start, end) = at(text, "invariant true");
    assert_eq!(diagnostics(text), [(SyntaxInvalidSection, start, end)]);
    // A type member and an interface member may.
    assert!(
        diagnostics("type A = U8 do fn f {v: Self} r: U8 requires true do return 1u8 endfn endtype")
            .is_empty()
    );
    // A named declaration inside a body is no expression.
    let text =
        "fn f {} r: I32 do fn g {} s: I32 do return 1i32 endfn return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 18, 53)]);
    for inner in ["type B = U8", "interface I", "test \"t\" {} do endtest"] {
        let text = format!("fn f {{}} r: I32 do {inner} return 1i32 endfn");
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidForm, 18, 18 + inner.len())],
            "{text}"
        );
    }
}

#[test]
fn only_a_type_member_among_members_declares_visibility() {
    // A static member of a type declares its own access.
    assert!(
        diagnostics(
            "type A = U8\n  do fn f\n    {} r: U8\n    visibility @public\n    do\n      return 1u8\n  endfn\nendtype"
        )
        .is_empty()
    );
    // A member of an interface has the interface's access, a default
    // member included.
    for member in [
        "fn f {v: Self} r: U8 visibility @public endfn",
        "fn f {v: Self} r: U8 visibility @private do return 1u8 endfn",
        "proc p {v: Self} r: U8 visibility @public endproc",
    ] {
        let text = format!("interface I do\n  {member} endinterface");
        let section = if member.contains("@private") {
            "visibility @private"
        } else {
            "visibility @public"
        };
        let (start, end) = at(&text, section);
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidSection, start, end)],
            "{text}"
        );
    }
    // A member of an `impl` has the access of the member it implements, in
    // a type and in an interface.
    for text in [
        "type A = U8\n  do impl P\n    do fn f {v: Self} r: U8 visibility @public do return 1u8 endfn\n  endimpl\nendtype",
        "interface P\n  do impl A\n    do fn f {v: Self} r: U8 visibility @public do return 1u8 endfn\n  endimpl\nendinterface",
    ] {
        let (start, end) = at(text, "visibility @public");
        assert_eq!(
            diagnostics(text),
            [(SyntaxInvalidSection, start, end)],
            "{text}"
        );
    }
}

#[test]
fn anonymous_callables_have_distinct_openers_and_closers() {
    for body in [
        "fn {} x: I32 do return 1i32 endfn",
        "proc {} x: I32 do return 1i32 endproc",
        "lambda {} x: I32 do return 1i32 endfn",
        "procLambda {} x: I32 do return 1i32 endlambda",
    ] {
        let source = format!("let value: (Fn {{}} I32) = {body}");
        assert!(!diagnostics(&source).is_empty(), "{source}");
    }
}

#[test]
fn anonymous_callables() {
    let text = "let inc: (Fn {I32} I32) = lambda {value: I32} next: I32 do return (I32.add value 1i32) endlambda";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let Declaration::Let(value) = module(&document).unwrap().declarations()[0] else {
        panic!("a module value");
    };
    let ExprForm::Postfix(postfix) = value.value().unwrap().form() else {
        panic!("a postfix form");
    };
    let Some(Primary::Callable(callable)) = postfix.primary() else {
        panic!("an anonymous fn");
    };
    assert!(callable.is_anonymous());
    assert!(callable.name().is_none());
    assert_eq!(callable.node().kind(), SyntaxKind::AnonFn);
    assert_eq!(callable.result().unwrap().0.text(), "next");
    let text = "let p: (Proc {Str} Void {Out}) = procLambda {s: Str} r: Void performs {Out} do return void endprocLambda";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    assert!(tree(text).contains("(anonProc procLambda _ (signature (params {"));
    // A name after the keyword makes it a declaration, no expression.
    let text = "let g: (Fn {} I32) = fn h {} r: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 21, 56)]);
    // An anonymous callable has no name, visibility, doc, or provider; a
    // `fn` has no `performs`.
    for section in [
        "visibility @public",
        "doc \"\"\"d\"\"\"",
        "performs {X}",
        "external @compiler",
    ] {
        let text = format!(
            "let f: (Fn {{}} I32) = lambda {{}} r: I32 {section} do return 1i32 endlambda"
        );
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidSection, 38, 38 + section.len())],
            "{text}"
        );
    }
    // Type parameters, `given`, and guards are admitted, and `do` is required.
    assert!(
        diagnostics("let f: (Fn {} I32) = lambda {} r: I32 generic {T} where T: Any requires a else b endrequires ensures c do return 1i32 endlambda")
            .is_empty()
    );
    let text = "let f: (Fn {} I32) = lambda {} r: I32 endlambda";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 38, 47)]);
}

#[test]
fn test_declarations() {
    let text =
        "test \"adds one\" {}\n  do\n    (assert.equal 2u64 (add 1u64 1u64))\nendtest";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = tests(&document)[0];
    assert_eq!(view.name(), Some("\"adds one\""));
    assert_eq!(view.name_value().as_deref(), Some("adds one"));
    assert!(view.takes().is_none());
    let statements = view.body().unwrap().statements();
    assert!(matches!(statements.as_slice(), [Statement::Expr(_)]));
    let text = "test \"reads\" {world: TestWorld} performs {TestWorld} do (assert.true true) endtest";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        tree(text),
        "(source (test test _ \"reads\" _ (params { (path world) : _ (path TestWorld) }) _ (performs performs _ (row { (path TestWorld) })) _ do _ (body (postfix (group ( (postfix assert . true) _ (postfix true) )))) _ endtest))"
    );
    let view = tests(&document)[0];
    assert_eq!(view.takes().unwrap().0.node().kind(), SyntaxKind::Path);
    assert_eq!(view.performs().unwrap().paths()[0].dotted(), "TestWorld");
    // `takes` admits exactly one bare-name parameter; anything else is
    // `@syntax.invalidForm` at the section, from `takes` to its brace's end.
    for params in ["{a: A b: B}", "{{a b}: A}"] {
        let text = format!("test \"x\" {params} do (assert.true true) endtest");
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidForm, 9, 9 + params.len())],
            "{text}"
        );
    }
    // The name is free.
    let text = "test \"x\" {sandbox: TestWorld} do (assert.true true) endtest";
    assert!(diagnostics(text).is_empty());
    // A test admits no `labelled` section.
    let text = "test \"x\" {world: TestWorld = w} do (assert.true true) endtest";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 9, 31)]);
    // A test has a name and a body, and no signature but `takes`.
    let text = "test do endtest";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 15)]);
    let text = "test x do endtest";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 17)]);
    let text = "test \"t\" endtest";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 16)]);
    let text = "test \"t\" {} r: Void do endtest";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, 30)]);
}

#[test]
fn fn_recovery() {
    let text = "fn f takes {x: I32 {} r: I32 do return x endfn\nfn g {} r: I32 do return 1i32 endfn";
    let document = source(text);
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxUnmatchedDelimiter, 41, 46)]
    );
    // The innermost unmatched delimiter is the parameter brace.
    let related = document.diagnostics()[0].related();
    assert_eq!(related.len(), 1);
    assert_eq!((related[0].span.start(), related[0].span.end()), (11, 12));
    let views = callables(&document);
    assert_eq!(views.len(), 2);
    assert_eq!(views[1].name().unwrap().text(), "g");
    assert_eq!(views[1].result().unwrap().0.text(), "r");
    assert_eq!(views[1].body().unwrap().statements().len(), 1);
}
