//! Callables: labelled parameters and their constant defaults, anonymous
//! `fn` and its captures, `Fn` types with labels, function values,
//! constructors that are not values, joint generic inference, generic
//! anonymous callables, and tail calls. Expectations come from the source
//! and type chapters.

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_ir::{CallTarget, Expr, FunctionBody};

use super::{SOURCE, at, faults, run, value};
use crate::check::check_source;

const PAD: &str = "fn pad {s: Str width: U64 = 4u64} r: U64 \
                   do return width endfn\n";

#[test]
fn a_labelled_argument_after_positionals_keeps_its_parameter() {
    // The arguments are bound in written order before the call, and each
    // still reaches its own parameter.
    let source = "fn main {} r: I32 do return (f 2i32 n = 5i32) endfn\nfn f {m: I32 n: I32 = 0i32} r: I32 do return (I32.sub m n) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "-3i32").as_str()));
}

/// The functions `body` calls directly, in the order an execution reaches
/// them: a `let` runs its value before its body, a sequence runs in order,
/// and a call runs its callee, then its positional arguments, then its
/// labelled arguments in written order, then the callee itself, in a tail
/// position or not
/// (`vibra-interp`'s `evaluation_order_is_callee_positional_then_labelled_as_written`).
fn calls_in_order(body: &Expr, names: &[String], order: &mut Vec<String>) {
    match body {
        Expr::Let { value, body, .. } => {
            calls_in_order(&value.expr, names, order);
            calls_in_order(&body.expr, names, order);
        }
        Expr::Return(value) => calls_in_order(&value.expr, names, order),
        Expr::Sequence(statements) => {
            for statement in statements {
                calls_in_order(&statement.expr, names, order);
            }
        }
        Expr::Call { target, arguments } | Expr::TailCall { target, arguments } => {
            if let CallTarget::Value(callee) = target {
                calls_in_order(&callee.expr, names, order);
            }
            for argument in &arguments.positional {
                calls_in_order(&argument.expr, names, order);
            }
            for (_, argument) in &arguments.labelled {
                calls_in_order(&argument.expr, names, order);
            }
            if let CallTarget::Direct { function, .. } = target {
                order.extend(names.get(*function).cloned());
            }
        }
        _ => {}
    }
}

/// A call through a computed callee whose positional argument is written
/// before its labelled one: the callee runs first, then each operand in
/// written order (`docs/spec/06-runtime.md`, "Evaluation"), and each still
/// reaches its own parameter.
#[test]
fn a_computed_callee_runs_before_ordered_operands() {
    let source = "fn main {} r: U8 do return ((make) (pos) b = (arg)) endfn\nfn make {} f: (Fn {U8 b: U8} U8) do return lambda {a: U8 b: U8 = 0u8} r: U8 do return (U8.sub a b) endlambda endfn\nfn arg {} r: U8 do return 1u8 endfn\nfn pos {} r: U8 do return 10u8 endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u8", "9u8").as_str()));
    let bad = source.replace("(pos) b = (arg)", "b = (arg) (pos)");
    assert!(
        faults(&bad)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::SyntaxInvalidForm)
    );
    let result = check_source(SOURCE, source);
    let functions = result
        .module_set
        .as_ref()
        .map(|set| set.functions().to_vec())
        .unwrap_or_default();
    let names = functions
        .iter()
        .map(|function| function.name.rsplit('.').next().unwrap_or("").to_owned())
        .collect::<Vec<_>>();
    let main = functions
        .iter()
        .find(|function| function.name.ends_with(".main"));
    let mut order = Vec::new();
    if let Some(FunctionBody::Expr(body)) = main.map(|main| &main.body) {
        calls_in_order(&body.expr, &names, &mut order);
    }
    assert_eq!(order, ["make", "pos", "arg"]);
}

#[test]
fn a_default_is_a_constant_expression() {
    let source = "fn main {} r: U64 do return (pad \"x\") endfn\nfn compute {} r: U64 do return 4u64 endfn\nfn pad {s: Str width: U64 = (compute)} r: U64 do return width endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeNotConstant, at(source, "(compute)", 0))]
    );
    let source = "fn main {} r: U64 do return (pad \"x\") endfn\nlet four: U64 = 4u64\nfn pad {s: Str width: U64 = four} r: U64 do return width endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "4u64").as_str()));
    let source = "fn main {} r: I32 do return (size) endfn\ntype Shape = enum {empty: {} dot: {x: I32}}\nfn size {mode: Shape = (Shape.dot x = 3i32)} r: I32 do return match mode case (Shape.empty) do 0i32 endcase case (Shape.dot x = x) do x endcase endmatch endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "3i32").as_str()));
}

/// A dict of constants is a constant expression: its default holds its
/// entries in canonical key order, and a later duplicate key replaces the
/// earlier value (`docs/spec/02-type-system.md`, "Constant expressions and
/// constant patterns", "Dict keys, equality, and order").
#[test]
fn a_dict_is_a_labelled_default() {
    let entries = |keys: &str, pairs: &str| {
        format!(
            "{{format = @value.v2 typeInfo = {{kind = @list arguments = [{{kind = @tuple \
             arguments = [{keys} @i32]}}]}} value = {{kind = @list values = [{pairs}]}}}}"
        )
    };
    let source = "fn main {} r: (List {{I32 Atom} I32}) do return (Iter.collect (t)) endfn\nfn t {d: (Dict {I32 Atom} I32) = [{2i32 @b} = 1i32 {1i32 @z} = 2i32 {2i32 @a} = 3i32 {2i32 @b} = 4i32]} r: (Dict {I32 Atom} I32) do return d endfn\n";
    let key = "{kind = @tuple values = [";
    let expected = entries(
        "{kind = @tuple arguments = [@i32 @atom]}",
        &format!(
            "{{kind = @tuple values = [{key}1i32 @z]}} 2i32]}} \
             {{kind = @tuple values = [{key}2i32 @a]}} 3i32]}} \
             {{kind = @tuple values = [{key}2i32 @b]}} 4i32]}}"
        ),
    );
    assert_eq!(run(source).as_deref(), Ok(expected.as_str()));
    let source = "fn main {} r: (List {Bool I32}) do return (Iter.collect (t)) endfn\n\
                  fn t {d: (Dict Bool I32) = [true = 1i32 false = 2i32]} \
                  r: (Dict Bool I32) do return d endfn\n";
    let bool_type = "{kind = @declared path = @std.bool.Bool seed = \
                     \"sha256:4268661a9b49c6b0bb8e217b87210f192a927e613ae076c3286270365f3334c7\" \
                     arguments = []}";
    let case = |name: &str| {
        format!("{{kind = @enum typeInfo = {bool_type} variant = @{name}}}")
    };
    let expected = entries(
        bool_type,
        &format!(
            "{{kind = @tuple values = [{} 2i32]}} {{kind = @tuple values = [{} 1i32]}}",
            case("false"),
            case("true")
        ),
    );
    assert_eq!(run(source).as_deref(), Ok(expected.as_str()));
    // A written argument replaces the default, and a lookup finds by key.
    let source = "fn main {} r: I32 do return (I32.add (get) (get d = [@x = 9i32])) endfn\nfn get {d: (Dict Atom I32) = [@y = 1i32 @x = 2i32 @y = 3i32]} r: I32 do return match (d @x) case (Option.some value = v) do v endcase case (Option.none) do 0i32 endcase endmatch endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "11i32").as_str()));
}

#[test]
fn a_dict_default_holds_only_constants() {
    let source = "fn main {} r: U64 do return (List.length (Dict.entries (t))) endfn\nfn k {} r: U8 do return 1u8 endfn\nfn t {d: (Dict U8 U8) = [(k) = 1u8]} r: (Dict U8 U8) do return d endfn\n";
    assert_eq!(
        faults(source),
        [(
            DiagnosticCode::TypeNotConstant,
            at(source, "[(k) = 1u8]", 0)
        )]
    );
}

/// A declared key type is ordered by its own `Ordered` implementation, which
/// only running it applies, so a dict keyed by it is no constant expression,
/// whatever its number of entries; a dict keyed by a tuple of `Str` and an
/// atom is one.
#[test]
fn a_dict_keyed_by_its_own_order_is_no_constant() {
    let key = "type Key = U8 do impl Ordered do fn compare {left: Self right: Self} order: Ordering do let (Key l) = left let (Key r) = right return (Ordered.compare r l) endfn endimpl endtype\nfn main {} r: U64 do return (List.length (Dict.entries (t))) endfn\n";
    for default in [
        "[(Key 1u8) = 1u8 (Key 2u8) = 2u8]",
        "[(Key 1u8) = 1u8]",
        "[{(Key 1u8) @a} = 1u8]",
    ] {
        let key_type = if default.starts_with("[{") {
            "{Key Atom}"
        } else {
            "Key"
        };
        let source = format!(
            "{key}fn t {{d: (Dict {key_type} U8) = {default}}} \
             r: (Dict {key_type} U8) do return d endfn\n"
        );
        assert_eq!(
            faults(&source),
            [(DiagnosticCode::TypeNotConstant, at(&source, default, 0))],
            "{source}"
        );
    }
    let source = "fn main {} r: U64 do return (List.length (Dict.entries (t))) endfn\n\
                  fn t {d: (Dict {Str Atom} U8) = [{\"b\" @a} = 1u8 {\"a\" @b} = 2u8]} \
                  r: (Dict {Str Atom} U8) do return d endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "2u64").as_str()));
}

/// A default whose type mentions a type parameter is valid when it checks at
/// that type for every instantiation; its value is the same at each one.
#[test]
fn a_default_may_mention_a_type_parameter() {
    let pad = "fn pad {xs: (List T) tail: (List T) = [] spare: (Option T) = (Option.none)} r: U64 generic {T} do let n = match spare case (Option.some value = _) do 1u64 endcase case (Option.none) do 0u64 endcase endmatch return (U64.add n (List.length (List.concat xs tail))) endfn\n";
    let source = format!(
        "fn main {{}} r: U64 do return (U64.add (pad [1i32 2i32]) \
         (pad [\"a\"] tail = [\"b\" \"c\"] spare = (Option.some value = \"d\"))) endfn\n{pad}"
    );
    assert_eq!(run(&source).as_deref(), Ok(value("u64", "6u64").as_str()));
    // Through a generic caller, whose own parameter fixes the callee's.
    let source = format!(
        "fn main {{}} r: U64 do return (outer @a) endfn\nfn outer {{u: U}} r: U64 generic {{U}} do return (pad [u u]) endfn\n{pad}"
    );
    assert_eq!(run(&source).as_deref(), Ok(value("u64", "2u64").as_str()));
    // Through a function value, whose call takes the default the function
    // carries.
    let source = format!(
        "fn main {{}} r: U64 do let f: (Fn {{(List I32) tail: (List I32) spare: (Option I32)}} U64) = pad return (f [7i32]) endfn\n{pad}"
    );
    assert_eq!(run(&source).as_deref(), Ok(value("u64", "1u64").as_str()));
    // An anonymous `fn` whose default mentions the enclosing parameter.
    let source = "fn main {} r: U64 do return (wrap @a) endfn\nfn wrap {v: T} r: U64 generic {T} do let g = lambda {x: T xs: (List T) = []} r: U64 do return (List.length (List.append xs x)) endlambda return (U64.add (g v) (g v xs = [v v])) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "4u64").as_str()));
}

/// A default that holds a value of the type parameter does not check at it
/// for every instantiation.
#[test]
fn a_default_must_check_at_every_instantiation() {
    let source = "fn main {} r: U64 do return (pad [1i32]) endfn\nfn pad {xs: (List T) tail: (List T) = [1i32]} r: U64 generic {T} do return (List.length (List.concat xs tail)) endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeMismatch, at(source, "1i32", 1))]
    );
    let source = "fn main {} r: I32 do return (pick 1i32) endfn\nfn pick {x: T other: T = 0i32} r: T generic {T} do return other endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeMismatch, at(source, "0i32", 0))]
    );
}

#[test]
fn a_fn_type_has_its_labels() {
    let source = format!(
        "fn main {{}} r: U64 do let f: (Fn {{Str width: U64}} U64) = pad return (f \"x\") endfn\n{PAD}"
    );
    assert_eq!(run(&source).as_deref(), Ok(value("u64", "4u64").as_str()));
    let source = format!(
        "fn main {{}} r: U64 do let f: (Fn {{Str}} U64) = pad return (f \"x\") endfn\n{PAD}"
    );
    assert_eq!(
        faults(&source),
        [(DiagnosticCode::TypeMismatch, at(&source, "pad", 0))]
    );
}

/// Each label of a callable type names one input: a repeated one is
/// `@type.typeArgumentMismatch` at the second (`docs/spec/02-type-system.md`,
/// "Callable types").
#[test]
fn a_callable_type_names_each_label_once() {
    let source = format!(
        "fn main {{}} r: U64 do let f: (Fn {{Str width: U64 width: U64}} U64) = pad return (f \"x\") endfn\n{PAD}"
    );
    assert_eq!(
        faults(&source),
        [(
            DiagnosticCode::TypeTypeArgumentMismatch,
            at(&source, "width", 1)
        )]
    );
    let source = "fn run {p: (Proc {I32 n: U8 n: U8} Void)} r: I32 \
                  do return 1i32 endfn\n";
    let second = at(source, "n: U8", 1).start();
    assert_eq!(
        faults(source),
        [(
            DiagnosticCode::TypeTypeArgumentMismatch,
            ByteSpan::new(second, second + 1)
        )]
    );
    // Two labels, each once, are an ordinary callable type.
    let source = "fn main {} r: U64 do let f: (Fn {Str depth: U64 width: U64} U64) = two return (f \"x\") endfn\nfn two {s: Str width: U64 = 4u64 depth: U64 = 1u64} r: U64 do return (U64.add width depth) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "5u64").as_str()));
}

#[test]
fn an_anonymous_fn_captures_by_value() {
    let source = "fn main {} r: I32 do let base = 10i32 let add = lambda {x: I32} r: I32 do return (I32.add x base) endlambda return (add 1i32) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "11i32").as_str()));
    // A capture through two anonymous callables.
    let source = "fn main {} r: I32 do let base = 10i32 let outer = lambda {} g: (Fn {I32} I32) do return lambda {x: I32} r: I32 do return (I32.add x base) endlambda endlambda return ((outer) 2i32) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "12i32").as_str()));
}

#[test]
fn a_generic_anonymous_fn_elsewhere_takes_its_expected_type() {
    let source = "fn main {} r: I32 do return (apply lambda {x: T} r: T generic {T} do return x endlambda 1i32) endfn\nfn apply {f: (Fn {I32} I32) v: I32} r: I32 do return (f v) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "1i32").as_str()));
    let source = "fn main {} r: I32 do let _ = lambda {x: T} r: T generic {T} do return x endlambda return 1i32 endfn\n";
    let start = source.find("lambda").unwrap_or(0);
    let end = source
        .find("endlambda")
        .map_or(0, |end| end + "endlambda".len());
    assert_eq!(
        faults(source),
        [(
            DiagnosticCode::TypeAmbiguousInference,
            ByteSpan::new(start, end)
        )]
    );
}

/// With nothing expected, a declared type or a case named without being
/// applied is `@type.mismatch` at the name, as it is where a function is
/// expected (`docs/spec/02-type-system.md`, "Functions as values").
#[test]
fn a_constructor_with_nothing_expected_is_not_a_value() {
    let source = "type Celsius = F64\nfn main {} r: F64 do let f = Celsius return 1.0f64 endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeMismatch, at(source, "Celsius", 1))]
    );
    let source = "type Shape = enum {empty: {} dot: {x: I32}}\nfn main {} r: I32 do let s = Shape.dot return 1i32 endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeMismatch, at(source, "Shape.dot", 0))]
    );
    // A non-callable expected type is no different.
    let source = "type Celsius = F64\nfn main {} r: F64 do let f: F64 = Celsius return f endfn\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeMismatch, at(source, "Celsius", 1))]
    );
    // Applied, the same names are constructions.
    let source = "type Shape = enum {empty: {} dot: {x: I32}}\nfn main {} r: I32 do let s = (Shape.dot x = 2i32) return match s case (Shape.dot x = x) do x endcase case (Shape.empty) do 0i32 endcase endmatch endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "2i32").as_str()));
}

#[test]
fn inference_is_joint_over_every_operand() {
    let pick = "fn pick {a: T b: T} r: T generic {T} do return a endfn\n";
    let source = format!(
        "fn main {{}} r: I64 do let n: I64 = (pick 1 2i64) return n endfn\n{pick}"
    );
    assert_eq!(run(&source).as_deref(), Ok(value("i64", "1i64").as_str()));
    let source = format!("fn main {{}} r: I64 do return (pick 1 2i64) endfn\n{pick}");
    assert_eq!(run(&source).as_deref(), Ok(value("i64", "1i64").as_str()));
    let source = format!(
        "fn main {{}} r: I32 do let n = (pick 1i32 \"x\") return 1i32 endfn\n{pick}"
    );
    assert_eq!(
        faults(&source),
        [(
            DiagnosticCode::TypeArgumentMismatch,
            at(&source, "\"x\"", 0)
        )]
    );
}

#[test]
fn a_tail_call_through_a_value_or_a_closure() {
    let source = "fn main {} r: U64 do return (count 100000u64) endfn\nfn count {n: U64} r: U64 do let step = lambda {m: U64} r: U64 do if (Equatable.equal m 0u64) do return 0u64 endif return (count (U64.sub m 1u64)) endlambda return (step n) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "0u64").as_str()));
}

#[test]
fn an_anonymous_fn_has_labelled_defaults() {
    let source = "fn main {} r: I32 do let f = lambda {x: I32 d: I32 = 1i32} r: I32 do return (I32.add x d) endlambda return (I32.add (f 1i32) (f 1i32 d = 5i32)) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "8i32").as_str()));
}

#[test]
fn a_generic_anonymous_fn_captures_and_nests() {
    let source = "fn main {} r: I32 do let base = 1i32 let k = lambda {x: T} r: {T I32} generic {T} do return {x base} endlambda let {_ n} = (k \"a\") return n endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "1i32").as_str()));
    let source = "fn main {} r: I32 do return (wrap 3i32) endfn\nfn wrap {v: T} r: T generic {T} do let id = lambda {x: U} r: U generic {U} do return x endlambda return (id v) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "3i32").as_str()));
}

#[test]
fn a_result_type_argument_comes_from_the_expected_type() {
    let source = "fn main {} r: I32 do let o: (Option I32) = (none) return match o case (Option.some value = v) do v endcase case (Option.none) do 7i32 endcase endmatch endfn\nfn none {} r: (Option T) generic {T} do return (Option.none) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "7i32").as_str()));
}

#[test]
fn a_never_typed_call_leaves() {
    // A call whose result is `Never` ends its path, as a branch and as the
    // last statement of a body.
    let source = "fn main {} r: I32 do if true do return 1i32 else (spin 0i32) endif endfn\nfn spin {n: I32} r: Never do (spin n) endfn\nfn halt {} r: I32 do (spin 0i32) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "1i32").as_str()));
}

#[test]
fn library_constants_keep_their_values() {
    use vibra_fmt::format_document;
    use vibra_syntax::parse_source;

    let format = |source: &str| {
        format_document(&parse_source(None, source.as_bytes())).unwrap_or_default()
    };
    for source in [
        include_str!(
            "../../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-library-constant-default/main.vib"
        ),
        include_str!(
            "../../../../../conformance/cases/CONTRACT/V2-CONTRACT-library-constant-guard/main.vib"
        ),
        include_str!(
            "../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-library-constant-pattern/main.vib"
        ),
    ] {
        let formatted = format(source);
        assert_eq!(format(&formatted), formatted);
        assert_eq!(run(&formatted).as_deref(), Ok(value("u8", "1u8").as_str()));
    }
}

#[test]
fn library_constants_still_require_constant_elements() {
    let source = "fn pick {xs: Bytes = (Bytes [(compute)])} r: Bytes do return xs endfn\n\
                  fn compute {} r: U8 do return 1u8 endfn\n";
    assert_eq!(
        faults(source),
        [(
            DiagnosticCode::TypeNotConstant,
            at(source, "(Bytes [(compute)])", 0)
        )]
    );
}
