//! Expressions, statements, patterns, and the module value `let`.

use vibra_diagnostics::DiagnosticCode::{
    self, NameReservedDeclaration, NameReservedLabel,
    SyntaxInvalidForm, SyntaxMisplacedBinding,
    SyntaxUnmatchedDelimiter,
};
use vibra_syntax::source::{
    Declaration, Expr, ExprForm, ModuleLet, Pattern, PatternForm, Postfix, Primary,
    Statement, Suffix,
};
use vibra_syntax::{Document, SyntaxKind, module, parse_source, tree_document};

use crate::support::codes;

fn source(text: &str) -> Document {
    parse_source(None, text.as_bytes())
}

fn diagnostics(text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    codes(source(text).diagnostics())
}

/// The module values of a document.
fn values(document: &Document) -> Vec<ModuleLet<'_>> {
    module(document)
        .unwrap()
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Let(view) => Some(view),
            _ => None,
        })
        .collect()
}

/// The postfix form of an expression with no prefix.
fn postfix<'a>(expr: &Expr<'a>) -> Postfix<'a> {
    match expr.form() {
        ExprForm::Postfix(postfix) => postfix,
        other => panic!("not a postfix form: {other:?}"),
    }
}

/// The value of the first module value of an accepted document.
fn accepted(text: &str) -> Document {
    let document = source(text);
    assert!(
        document.diagnostics().is_empty(),
        "{text:?}: {:?}",
        codes(document.diagnostics())
    );
    document
}

fn name(primary: Option<Primary<'_>>) -> String {
    match primary {
        Some(Primary::Name(name)) => name.text().to_owned(),
        other => panic!("not a name: {other:?}"),
    }
}

/// Walks every view under an expression, iteratively, so that the views of
/// any tree are total.
pub(crate) fn walk(expr: Option<Expr<'_>>) {
    enum Work<'a> {
        Expr(Expr<'a>),
        Pattern(Pattern<'a>),
        Statements(Vec<Statement<'a>>),
    }
    let mut work: Vec<Work<'_>> = expr.into_iter().map(Work::Expr).collect();
    while let Some(item) = work.pop() {
        match item {
            Work::Statements(statements) => {
                for statement in statements {
                    match statement {
                        Statement::Expr(expr) => work.push(Work::Expr(expr)),
                        Statement::Let(binding) => {
                            work.extend(binding.pattern().map(Work::Pattern));
                            work.extend(binding.value().map(Work::Expr));
                            let _ = binding.written_type();
                            if let Some(body) = binding.fallback() {
                                work.push(Work::Statements(body.statements()));
                            }
                        }
                    }
                }
            }
            Work::Pattern(pattern) => match pattern.form() {
                PatternForm::Apply {
                    positional,
                    labelled,
                    ..
                } => {
                    work.extend(positional.into_iter().map(Work::Pattern));
                    work.extend(labelled.into_iter().map(|(_, p)| Work::Pattern(p)));
                }
                PatternForm::Tuple(items) | PatternForm::List(items) => {
                    work.extend(items.into_iter().map(Work::Pattern));
                }
                PatternForm::Record(fields) => {
                    work.extend(fields.into_iter().map(|(_, p)| Work::Pattern(p)));
                }
                PatternForm::Discard
                | PatternForm::Literal(_)
                | PatternForm::Path(_) => {}
            },
            Work::Expr(expr) => match expr.form() {
                ExprForm::Return(inner)
                | ExprForm::Try(inner)
                | ExprForm::Await(inner) => {
                    work.push(Work::Expr(inner));
                }
                ExprForm::Let(binding) => {
                    work.push(Work::Statements(vec![Statement::Let(binding)]));
                }
                ExprForm::Postfix(postfix) => {
                    for suffix in postfix.suffixes() {
                        if let Suffix::Call(arguments) = suffix {
                            work.extend(
                                arguments.into_iter().map(|a| Work::Expr(a.value)),
                            );
                        }
                    }
                    match postfix.primary() {
                        Some(Primary::Tuple(items) | Primary::List(items)) => {
                            work.extend(items.into_iter().map(Work::Expr));
                        }
                        Some(Primary::Record(fields)) => {
                            work.extend(fields.into_iter().map(|(_, e)| Work::Expr(e)));
                        }
                        Some(Primary::Dict(entries)) => {
                            for (key, value) in entries {
                                work.push(Work::Expr(key));
                                work.push(Work::Expr(value));
                            }
                        }
                        Some(Primary::If(view)) => {
                            work.extend(view.condition().map(Work::Expr));
                            for body in [view.then_body(), view.else_body()]
                                .into_iter()
                                .flatten()
                            {
                                work.push(Work::Statements(body.statements()));
                            }
                        }
                        Some(Primary::Match(view)) => {
                            work.extend(view.subject().map(Work::Expr));
                            for arm in view.arms() {
                                work.extend(arm.pattern().map(Work::Pattern));
                                if let Some(body) = arm.body() {
                                    work.push(Work::Statements(body.statements()));
                                }
                            }
                        }
                        Some(Primary::Operand(expr)) => work.push(Work::Expr(expr)),
                        Some(Primary::Do(view)) => {
                            if let Some(body) = view.body() {
                                work.push(Work::Statements(body.statements()));
                            }
                        }
                        _ => {}
                    }
                }
            },
        }
    }
}

#[test]
fn application() {
    let document = accepted("let a: I32 = ((choose c) x)");
    let value = values(&document)[0].value().unwrap();
    let form = postfix(&value);
    assert_eq!(name(form.primary()), "choose");
    let suffixes = form.suffixes();
    assert_eq!(suffixes.len(), 2);
    for (suffix, argument) in suffixes.iter().zip(["c", "x"]) {
        let Suffix::Call(arguments) = suffix else {
            panic!("an application");
        };
        assert_eq!(arguments.len(), 1);
        assert_eq!(name(postfix(&arguments[0].value).primary()), argument);
    }
    // Each call, the head and the two arguments have a form.
    let tree = tree_document(&document).unwrap();
    assert_eq!(tree.matches("@postfix").count(), 5);
}

#[test]
fn nullary_and_value() {
    let document = accepted("let a: I32 = (f)\nlet g: (Fn {} I32) = f");
    let lets = values(&document);
    let call = lets[0].value().unwrap();
    assert!(
        matches!(postfix(&call).suffixes().as_slice(), [Suffix::Call(arguments)] if arguments.is_empty())
    );
    let value = lets[1].value().unwrap();
    assert!(postfix(&value).suffixes().is_empty());
    assert_eq!(postfix(&value).dotted().as_deref(), Some("f"));
}

#[test]
fn labelled_arguments_keep_their_order() {
    let document =
        accepted("let u: User = (User id = (UserId 1u64) name = \"Ada\")");
    let value = values(&document)[0].value().unwrap();
    let [Suffix::Call(arguments)] =
        <[Suffix<'_>; 1]>::try_from(postfix(&value).suffixes()).unwrap()
    else {
        panic!("one application");
    };
    let labels: Vec<&str> = arguments
        .iter()
        .map(|argument| argument.label.unwrap().text())
        .collect();
    assert_eq!(labels, ["id", "name"]);
}

#[test]
fn field_path() {
    let document = accepted("let n: U64 = (Str.length user.name)");
    let value = values(&document)[0].value().unwrap();
    let form = postfix(&value);
    assert_eq!(name(form.primary()), "Str");
    let suffixes = form.suffixes();
    let [Suffix::Field(field), Suffix::Call(arguments)] = suffixes.as_slice() else {
        panic!("a field read, then an application");
    };
    assert_eq!(field.text(), "length");
    assert_eq!(
        postfix(&arguments[0].value).dotted().as_deref(),
        Some("user.name")
    );
}

#[test]
fn products() {
    let document = accepted(
        "let t: {Str U64} = {\"Ada\" 42u64}\nlet r: {name: Str id: U64} = {name = \"Ada\" id = 42u64}",
    );
    let lets = values(&document);
    let tuple = lets[0].value().unwrap();
    assert!(
        matches!(postfix(&tuple).primary(), Some(Primary::Tuple(items)) if items.len() == 2)
    );
    let record = lets[1].value().unwrap();
    let Some(Primary::Record(fields)) = postfix(&record).primary() else {
        panic!("a record value");
    };
    let labels: Vec<&str> = fields.iter().map(|(label, _)| label.text()).collect();
    assert_eq!(labels, ["name", "id"]);
}

#[test]
fn collections() {
    let document = accepted(
        "let l: (List I32) = [1i32 2i32]\nlet d: (Dict Str Str) = [\"name\" = \"Ada\" \"role\" = \"dev\"]\nlet e: (Dict Str Str) = [=]\nlet z: (List I32) = []",
    );
    let primaries: Vec<Primary<'_>> = values(&document)
        .iter()
        .map(|value| postfix(&value.value().unwrap()).primary().unwrap())
        .collect();
    assert!(matches!(&primaries[0], Primary::List(items) if items.len() == 2));
    assert!(matches!(&primaries[1], Primary::Dict(entries) if entries.len() == 2));
    assert!(matches!(&primaries[2], Primary::Dict(entries) if entries.is_empty()));
    assert!(matches!(&primaries[3], Primary::List(items) if items.is_empty()));
}

#[test]
fn a_mixed_brace_or_bracket_form_is_invalid_over_the_form() {
    assert_eq!(
        diagnostics("let r: {name: Str} = {name = \"Ada\" 1u8}"),
        [(SyntaxInvalidForm, 21, 39)]
    );
    assert_eq!(
        diagnostics("let r: {Str} = {\"Ada\" name = 1u8}"),
        [(SyntaxInvalidForm, 15, 33)]
    );
    assert_eq!(
        diagnostics("let d: (Dict Str Str) = [\"a\" = \"b\" \"c\"]"),
        [(SyntaxInvalidForm, 24, 39)]
    );
    assert_eq!(
        diagnostics("let d: (Dict Str Str) = [= \"c\"]"),
        [(SyntaxInvalidForm, 24, 31)]
    );
}

#[test]
fn elseif_has_one_closer_and_independent_bodies() {
    let document = accepted(
        "let n: I32 = if p do 1i32 elseif q do 2i32 elseif r do 3i32 else 4i32 endif",
    );
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::If(view)) = postfix(&value).primary() else {
        panic!("conditional")
    };
    let names: Vec<_> = view
        .branches()
        .into_iter()
        .map(|(expr, body)| {
            assert_eq!(body.statements().len(), 1);
            name(postfix(&expr).primary())
        })
        .collect();
    assert_eq!(names, ["p", "q", "r"]);
    assert!(view.else_body().is_some());
    for invalid in [
        "if p then 1i32 endif",
        "if p do 1i32 elseif q 2i32 endif",
        "if p do 1i32 else 2i32 elseif q do 3i32 endif",
    ] {
        assert!(
            !diagnostics(&format!("let n: I32 = {invalid}")).is_empty(),
            "{invalid}"
        );
    }
}

#[test]
fn if_expression() {
    let document =
        accepted("let label: Str = if ready do \"go\" else \"wait\" endif");
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::If(view)) = postfix(&value).primary() else {
        panic!("an `if`");
    };
    assert_eq!(
        postfix(&view.condition().unwrap()).dotted().as_deref(),
        Some("ready")
    );
    assert_eq!(view.then_body().unwrap().statements().len(), 1);
    assert_eq!(view.else_body().unwrap().statements().len(), 1);
    // `then` and a condition are required; an empty body is a body.
    accepted("let a: Void = if ready do endif");
    assert_eq!(
        diagnostics("let a: I32 = if ready 1i32 endif"),
        [(SyntaxInvalidForm, 13, 32)]
    );
    assert_eq!(
        diagnostics("let a: I32 = if do 1i32 endif"),
        [(SyntaxInvalidForm, 13, 29)]
    );
}

#[test]
fn match_arms_end_at_their_own_closer() {
    let document = accepted(
        "let n: U64 = match value\n  case (Option.some value = text) do\n    (Str.length text)\n  endcase\n  case (Option.none) do\n    0u64\n  endcase\nendmatch",
    );
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Match(view)) = postfix(&value).primary() else {
        panic!("a `match`");
    };
    let arms = view.arms();
    assert_eq!(arms.len(), 2);
    for arm in &arms {
        assert_eq!(arm.body().unwrap().statements().len(), 1);
    }
    let PatternForm::Apply { path, labelled, .. } = arms[0].pattern().unwrap().form()
    else {
        panic!("a constructor pattern");
    };
    assert_eq!(path.dotted(), "Option.some");
    assert_eq!(labelled[0].0.text(), "value");
    let PatternForm::Apply {
        positional,
        labelled,
        ..
    } = arms[1].pattern().unwrap().form()
    else {
        panic!("a constructor pattern");
    };
    assert!(positional.is_empty() && labelled.is_empty());
}

#[test]
fn a_match_with_no_arm_is_invalid() {
    assert_eq!(
        diagnostics("let n: U64 = match value endmatch"),
        [(SyntaxInvalidForm, 13, 33)]
    );
    // Neither a subject nor a pattern is optional.
    assert_eq!(
        diagnostics("let n: U64 = match case _ 0u64 endmatch"),
        [(SyntaxInvalidForm, 13, 39)]
    );
    assert_eq!(
        diagnostics("let n: U64 = match v case endmatch"),
        [(SyntaxInvalidForm, 13, 34)]
    );
}

#[test]
fn do_block() {
    let document = accepted(
        "let n: I32 = block\n  let a = 1i32\n  (I32.add a a)\nendblock",
    );
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Do(view)) = postfix(&value).primary() else {
        panic!("a `do` block");
    };
    let statements = view.body().unwrap().statements();
    assert!(matches!(
        statements.as_slice(),
        [Statement::Let(_), Statement::Expr(_)]
    ));
    // A body holds statements and nothing else.
    assert_eq!(
        diagnostics("let n: I32 = block elseif endblock"),
        [(SyntaxInvalidForm, 13, 34)]
    );
}

#[test]
fn let_else() {
    let document = accepted(
        "let n: I32 = block\n  let (Option.some value = head) = (items 0u64) otherwise\n    return 0i32\n  endlet\n  head\nendblock",
    );
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Do(view)) = postfix(&value).primary() else {
        panic!("a `do` block");
    };
    let statements = view.body().unwrap().statements();
    let Statement::Let(binding) = &statements[0] else {
        panic!("a `let`");
    };
    assert!(matches!(
        binding.pattern().unwrap().form(),
        PatternForm::Apply { .. }
    ));
    assert!(binding.written_type().is_none());
    assert!(binding.value().is_some());
    let fallback = binding.fallback().unwrap().statements();
    let [Statement::Expr(fallback)] = fallback.as_slice() else {
        panic!("one statement");
    };
    assert!(matches!(fallback.form(), ExprForm::Return(_)));
    // A written type sits between the pattern and `be`.
    let document =
        accepted("let n: I32 = block let a: I32 = 1i32 a endblock");
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Do(view)) = postfix(&value).primary() else {
        panic!("a `do` block");
    };
    let Statement::Let(binding) = &view.body().unwrap().statements()[0] else {
        panic!("a `let`");
    };
    assert!(binding.written_type().is_some());
}

#[test]
fn a_let_in_an_operand_position_is_misplaced() {
    let text = "let n: I32 = (f let a = 1i32)";
    let document = source(text);
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxMisplacedBinding, 16, 19)]
    );
    let value = values(&document)[0].value().unwrap();
    let [Suffix::Call(arguments)] =
        <[Suffix<'_>; 1]>::try_from(postfix(&value).suffixes()).unwrap()
    else {
        panic!("one application");
    };
    assert!(matches!(arguments[0].value.form(), ExprForm::Let(_)));
    assert_eq!(
        diagnostics("let n: I32 = if let a = 1i32 do a endif"),
        [(SyntaxMisplacedBinding, 16, 19)]
    );
    assert_eq!(
        diagnostics("let n: I32 = let a = 1i32"),
        [(SyntaxMisplacedBinding, 13, 16)]
    );
}

#[test]
fn local_bindings_require_one_initializer_and_only_allow_otherwise() {
    assert_eq!(
        diagnostics("let n: I32 = block let a otherwise return 1i32 endlet a endblock"),
        [(SyntaxInvalidForm, 19, 53)]
    );
    for invalid in [
        "let a = 1i32 visibility @public endlet",
        "let a = 1i32 = 2i32",
        "let a = 1i32 otherwise return 0i32",
        "let a = 1i32 endlet",
    ] {
        assert!(!diagnostics(&format!("let n: I32 = block {invalid} a endblock")).is_empty());
    }
}

#[test]
fn return_try_await_nest_as_prefixes() {
    let document = accepted("let n: I32 = block return try await (f) endblock");
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Do(view)) = postfix(&value).primary() else {
        panic!("a `do` block");
    };
    let statements = view.body().unwrap().statements();
    let [Statement::Expr(expr)] = statements.as_slice() else {
        panic!("one statement");
    };
    let ExprForm::Return(operand) = expr.form() else {
        panic!("return");
    };
    let ExprForm::Try(operand) = operand.form() else {
        panic!("try");
    };
    let ExprForm::Await(operand) = operand.form() else {
        panic!("await");
    };
    assert_eq!(name(postfix(&operand).primary()), "f");
    // A prefix needs an operand.
    assert_eq!(
        diagnostics("let n: I32 = block return endblock"),
        [(SyntaxInvalidForm, 13, 34)]
    );
}

#[test]
fn return_is_not_the_operand_of_try_or_await() {
    // `unary = "try", unary | "await", unary | postfix`: `return` starts an
    // `expr`, never a `unary`, so it cannot follow `try` or `await`.
    let text = "fn f {} r: Void do try return void endfn";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 0, text.len())]);
    assert_eq!(
        diagnostics("let n: I32 = block await return (f) endblock"),
        [(SyntaxInvalidForm, 13, 44)]
    );
    assert_eq!(
        diagnostics("let n: I32 = block try await return (f) endblock"),
        [(SyntaxInvalidForm, 13, 48)]
    );
    assert_eq!(
        diagnostics("let n: I32 = (g try return x)"),
        [(SyntaxInvalidForm, 13, 29)]
    );
    // `return` before them, and `return` after `return`, stay valid.
    accepted("let n: I32 = block return try await (f) endblock");
    accepted("let n: I32 = block return return (f) endblock");
    accepted("fn f {} r: Void do return try void endfn");
}

#[test]
fn applications_require_a_head_and_ordered_arguments() {
    for invalid in ["()", "(x = y)", "(f x = y z)", "f(x)", "f()", "(f)(x)"] {
        let text = format!("let n: I32 = {invalid}");
        assert!(
            diagnostics(&text).iter().any(|d| d.0 == SyntaxInvalidForm),
            "{text}"
        );
    }
    accepted("let n: I32 = block (a) (b) endblock");
    accepted("let n: I32 = (f (a) b = (c))");
    let document = accepted("let n: I32 = (try factory x)");
    let expression = values(&document)[0].value().unwrap();
    let Some(Primary::Operand(head)) = postfix(&expression).primary() else {
        panic!("the callee must retain its prefix");
    };
    assert!(matches!(head.form(), ExprForm::Try(_)));
}

#[test]
fn a_reserved_label_is_recovered() {
    let document = source("let u: User = (User role = 1u8)");
    assert_eq!(codes(document.diagnostics()), [(NameReservedLabel, 20, 24)]);
    let value = values(&document)[0].value().unwrap();
    let [Suffix::Call(arguments)] =
        <[Suffix<'_>; 1]>::try_from(postfix(&value).suffixes()).unwrap()
    else {
        panic!("one application");
    };
    let label = arguments[0].label.unwrap();
    assert_eq!(label.text(), "role");
    assert!(label.is_reserved());
    assert_eq!(
        diagnostics("let r: R = {doc = 1u8}"),
        [(NameReservedLabel, 12, 15)]
    );
}

#[test]
fn a_reserved_opener_or_closer_as_a_label_is_one_reserved_label() {
    // Any reserved word followed by `=` at a label position is the label,
    // reported once, an opener or a closer included.
    for word in [
        "if",
        "do",
        "fn",
        "proc",
        "match",
        "let",
        "type",
        "use",
        "test",
        "impl",
        "interface",
        "endblock",
        "endif",
        "endfn",
        "endlet",
        "otherwise",
    ] {
        for (template, prefix) in [
            ("let x: U8 = (f W = 0u8)", "let x: U8 = (f "),
            ("let x: R = {W = 0u8}", "let x: R = {"),
            (
                "let x: R = {a = 1u8 W = 0u8}",
                "let x: R = {a = 1u8 ",
            ),
            ("type A of {W: U8} endtype", "type A of {"),
            ("type A of (Iter W = U8) endtype", "type A of (Iter "),
            (
                "fn f {W: Bool = false} r: Void do return void endfn",
                "fn f {",
            ),
            (
                "let x: U8 = match v case (P W = q) do 0u8 endcase endmatch",
                "let x: U8 = match v case (P ",
            ),
            (
                "let x: U8 = match v case {W = q} do 0u8 endcase endmatch",
                "let x: U8 = match v case {",
            ),
        ] {
            let text = template.replace('W', word);
            let at = prefix.len();
            let document = source(&text);
            assert_eq!(
                codes(document.diagnostics()),
                [(NameReservedLabel, at, at + word.len())],
                "{text}"
            );
        }
    }
    let document = source("let x: U8 = (f if = 0u8)");
    let value = values(&document)[0].value().unwrap();
    let [Suffix::Call(arguments)] =
        <[Suffix<'_>; 1]>::try_from(postfix(&value).suffixes()).unwrap()
    else {
        panic!("one application");
    };
    let label = arguments[0].label.unwrap();
    assert_eq!(label.text(), "if");
    assert!(label.is_reserved());
    // A binder or a result name that is an opener is the recovered name.
    let text = "fn f {do: I32} if: I32 do return 1i32 endfn";
    assert_eq!(
        diagnostics(text),
        [
            (NameReservedDeclaration, 6, 8),
            (NameReservedDeclaration, 15, 17)
        ]
    );
    // The word after the parameter vector is the result name, a closer included.
    let text = "fn f {} endblock: I32 do return 1i32 endfn";
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, 8, 16)]);
    // A closer before `:` still closes its construct: a dict key may be an
    // `if`.
    accepted("let d: (Dict U8 U8) = [if c do 1u8 else 2u8 endif = 0u8]");
}

/// A module value whose value is a `match` over `v` with one arm per
/// pattern, each with the body `0u8`.
fn match_text(patterns: &[&str]) -> String {
    let arms: String = patterns
        .iter()
        .map(|pattern| format!("  case {pattern} do\n    0u8\n  endcase\n"))
        .collect();
    format!("let n: U8 = match v\n{arms}endmatch")
}

#[test]
fn patterns() {
    let text = match_text(&[
        "_",
        "0i32",
        "\"a\"",
        "'x'",
        "@ok",
        "(Lookup.found value = v)",
        "(User name = n)",
        "(Celsius c)",
        "(Pair a b)",
        "{p q}",
        "{name = p}",
        "[p q]",
    ]);
    let document = accepted(&text);
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Match(view)) = postfix(&value).primary() else {
        panic!("a `match`");
    };
    let forms: Vec<PatternForm<'_>> = view
        .arms()
        .iter()
        .map(|arm| arm.pattern().unwrap().form())
        .collect();
    assert_eq!(forms.len(), 12);
    assert!(matches!(forms[0], PatternForm::Discard));
    let literal_kinds: Vec<SyntaxKind> = forms[1..5]
        .iter()
        .map(|form| match form {
            PatternForm::Literal(node) => node.kind(),
            other => panic!("not a literal: {other:?}"),
        })
        .collect();
    assert_eq!(
        literal_kinds,
        [
            SyntaxKind::Integer,
            SyntaxKind::String,
            SyntaxKind::Character,
            SyntaxKind::Atom
        ]
    );
    let applications: Vec<(String, usize, usize)> = forms[5..9]
        .iter()
        .map(|form| match form {
            PatternForm::Apply {
                path,
                positional,
                labelled,
            } => (path.dotted(), positional.len(), labelled.len()),
            other => panic!("not a constructor: {other:?}"),
        })
        .collect();
    assert_eq!(
        applications,
        [
            ("Lookup.found".to_owned(), 0, 1),
            ("User".to_owned(), 0, 1),
            ("Celsius".to_owned(), 1, 0),
            ("Pair".to_owned(), 2, 0)
        ]
    );
    assert!(matches!(&forms[9], PatternForm::Tuple(items) if items.len() == 2));
    assert!(matches!(&forms[10], PatternForm::Record(fields) if fields.len() == 1));
    assert!(matches!(&forms[11], PatternForm::List(items) if items.len() == 2));
    // A single name is a path, a binder or a nullary constructor.
    let document = accepted(&match_text(&["x", "Color.red"]));
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Match(view)) = postfix(&value).primary() else {
        panic!("a `match`");
    };
    for (arm, dotted) in view.arms().iter().zip(["x", "Color.red"]) {
        let PatternForm::Path(path) = arm.pattern().unwrap().form() else {
            panic!("a path");
        };
        assert_eq!(path.dotted(), dotted);
    }
}

#[test]
fn a_mixed_constructor_pattern_is_invalid_over_its_form() {
    let text = match_text(&["(User n id = i)"]);
    let start = text.find("(User n id").unwrap();
    assert_eq!(diagnostics(&text), [(SyntaxInvalidForm, start, start + 15)]);
    let text = match_text(&["{n id = i}"]);
    let start = text.find("{n id").unwrap();
    assert_eq!(diagnostics(&text), [(SyntaxInvalidForm, start, start + 10)]);
    let text = match_text(&["[id = i]"]);
    let start = text.find("[id").unwrap();
    assert_eq!(diagnostics(&text), [(SyntaxInvalidForm, start, start + 8)]);
}

#[test]
fn a_reserved_binder_is_recovered() {
    let text = match_text(&["(Lookup.found value = where)"]);
    let document = source(&text);
    let at = text.find("where").unwrap();
    assert_eq!(
        codes(document.diagnostics()),
        [(NameReservedDeclaration, at, at + 5)]
    );
    let value = values(&document)[0].value().unwrap();
    let Some(Primary::Match(view)) = postfix(&value).primary() else {
        panic!("a `match`");
    };
    let PatternForm::Apply { labelled, .. } = view.arms()[0].pattern().unwrap().form()
    else {
        panic!("a constructor pattern");
    };
    let PatternForm::Path(binder) = labelled[0].1.form() else {
        panic!("a binder");
    };
    assert!(binder.segments()[0].is_reserved());
    let text = match_text(&["{else = p}"]);
    let at = text.find("else").unwrap();
    assert_eq!(diagnostics(&text), [(NameReservedLabel, at, at + 4)]);
    let text = "let n: U8 = block let endblock = 1u8 0u8 endblock";
    let at = text.find("endblock =").unwrap();
    assert_eq!(diagnostics(text), [(NameReservedDeclaration, at, at + 8)]);
}

#[test]
fn a_float_or_void_is_no_pattern() {
    for pattern in ["1.5f64", "void"] {
        let text = match_text(&[pattern]);
        let start = text.find("match").unwrap();
        let end = text.find("endmatch").unwrap() + 8;
        assert_eq!(
            diagnostics(&text),
            [(SyntaxInvalidForm, start, end)],
            "{pattern}"
        );
    }
}

#[test]
fn module_value() {
    let document = accepted("let defaultRetries: U8 = 3u8");
    let view = values(&document)[0];
    assert_eq!(view.name().unwrap().text(), "defaultRetries");
    assert!(view.written_type().is_some());
    assert!(matches!(
        postfix(&view.value().unwrap()).primary(),
        Some(Primary::Literal(node)) if node.kind() == SyntaxKind::Integer
    ));
    let document = accepted(
        "let limit: U8 = 3u8\n  visibility @public\n  doc \"\"\"A limit.\"\"\"\nendlet",
    );
    let view = values(&document)[0];
    assert_eq!(view.visibility().unwrap().tag().unwrap().text(), "@public");
    assert_eq!(
        view.doc().unwrap().doc_string(),
        Some("\"\"\"A limit.\"\"\"")
    );
    assert!(view.value().is_some());
    for invalid in [
        "let a: U8 = 1u8 visibility @nowhere endlet",
        "let a: U8 = 1u8 = 2u8",
        "let n: U8 visibility @public = 0u8 endlet",
        "let n: U8 = 0u8 visibility @public",
        "let n: U8 = 0u8 endlet",
    ] {
        assert!(!diagnostics(invalid).is_empty(), "{invalid}");
    }
    accepted("let n: U8 = 0u8 visibility @public endlet");
    assert_eq!(
        diagnostics("let do: U8 = 1u8"),
        [(NameReservedDeclaration, 4, 6)]
    );
}

#[test]
fn a_module_value_is_a_name_a_type_and_no_fallback() {
    assert_eq!(diagnostics("let a: U8 ="), [(SyntaxUnmatchedDelimiter,0,3)]);
    for text in [
        "let {a b}: {U8 U8} = {1u8 2u8}",
        "let a = 1u8",
        "let a: U8 = 1u8 otherwise return 0u8 endlet",
        "let a: U8 endlet",
    ] {
        assert_eq!(
            diagnostics(text),
            [(SyntaxInvalidForm, 0, text.len())],
            "{text}"
        );
    }
}

#[test]
fn an_anonymous_callable_is_read_in_the_callable_grammar() {
    let text =
        "let f: (Fn {} I32) = lambda {} r: I32 do return 1i32 endlambda";
    assert!(diagnostics(text).is_empty());
    // Without `do`, it is invalid at its closer.
    let text = "let f: (Fn {} Void) = lambda {} r: Void endlambda";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 40, 49)]);
    // A named declaration is no expression.
    let text = "let f: U8 = type A of U8 endtype";
    assert_eq!(diagnostics(text), [(SyntaxInvalidForm, 12, 32)]);
}

#[test]
fn recovery_keeps_the_next_value_exact() {
    let text = "let a: I32 = (f endlet\nlet b: I32 = 1i32";
    let document = source(text);
    let diagnostics = document.diagnostics();
    assert_eq!(codes(diagnostics), [(SyntaxUnmatchedDelimiter, 16, 22)]);
    let related: Vec<(usize, usize)> = diagnostics[0]
        .related()
        .iter()
        .map(|related| (related.span.start(), related.span.end()))
        .collect();
    assert_eq!(related, [(13, 14)]);
    let lets = values(&document);
    assert_eq!(lets.len(), 2);
    assert_eq!(lets[1].name().unwrap().text(), "b");
    assert_eq!(lets[1].node().span().start(), 23);
    assert_eq!(lets[1].node().span().end(), text.len());
}

#[test]
fn deep_expression_nesting_is_shaped_without_recursion() {
    const DEPTH: usize = 100_000;
    for (open, close) in [
        ("if c do ", " endif"),
        ("block ", " endblock"),
        ("(f ", ")"),
        ("{", "}"),
        ("[", "]"),
        ("match v case _ do ", " endcase endmatch"),
    ] {
        let text = format!(
            "let a: I32 = {}x{}",
            open.repeat(DEPTH),
            close.repeat(DEPTH)
        );
        let document = source(&text);
        assert!(document.diagnostics().is_empty(), "{open}");
        assert!(tree_document(&document).unwrap().len() > DEPTH);
        drop(document);
    }
    let text = format!("let a: I32 = {}x", "return ".repeat(DEPTH));
    let document = source(&text);
    assert!(document.diagnostics().is_empty());
    walk(values(&document)[0].value());
    let text = format!(
        "let a: I32 = match v case {}x{} do 0i32 endcase endmatch",
        "[".repeat(DEPTH),
        "]".repeat(DEPTH)
    );
    assert!(source(&text).diagnostics().is_empty());
}

#[test]
fn guarded_cases_keep_when_contextual_and_require_arm_delimiters() {
    let src = "let x: U8 = match v case when when when do 1u8 endcase case _ do 0u8 endcase endmatch";
    let doc = accepted(src);
    let x = values(&doc)[0].value().unwrap();
    let Some(Primary::Match(view)) = postfix(&x).primary() else { panic!("expected match") };
    assert!(view.arms()[0].guard().is_some());
    assert!(view.arms()[1].guard().is_none());
    for invalid in ["when when when", "endcase", "do"] {
        assert!(!diagnostics(&src.replacen(invalid, "", 1)).is_empty());
    }
}
