//! `eval` (`docs/spec/05-tooling.md`, "Program arguments, execution and
//! evaluation"; Q23 to Q26): the subject, the decoder of its arguments, the
//! discharge of its bare `requires`, its limits, its observation error, its
//! fresh snapshot, and the absence of any host context.

use std::fs;
use std::path::Path;

use vibra_diagnostics::DiagnosticCode;
use vibra_interp::Limits;
use vibra_ir::{Type, encode_type};
use vibra_workspace::eval::{
    ArgumentRefusal, EVAL_LIMITS, EVAL_REDUCTIONS, EvalOutcome, EvalRequest,
    EvalResult, decode_argument, eval,
};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use crate::support::{LIBRARY, TempDir};

/// The functions of `@app.math`.
const MATH: &str = "fn double takes {n: I32} returns r: I32 do return (I32.add n n) endfn\n\
fn half takes {n: I32} returns r: I32 requires (Ordered.greater n 0i32) do return n endfn\n\
fn sum takes {a: I32 b: I32} returns r: I32 do return (I32.add a b) endfn\n\
fn scaled takes {n: I32} labelled {by: I32 be 3i32} returns r: I32 do return (I32.add n by) endfn\n\
fn first(T) takes {x: T} returns r: T do return x endfn\n\
fn adder returns r: (Fn {I32} I32) do return double endfn\n\
fn hidden returns r: Any do return double endfn\n\
fn planned returns r: Any do return (work) endfn\n\
fn built returns r: I32 do let p be (work) endlet return 1i32 endfn\n\
proc work returns r: I32 do return 1i32 endproc\n\
fn spin takes {n: I32} returns r: I32 do return (spin n) endfn\n\
fn grow takes {n: I32} returns r: (List I32) do return (List.append (grow n) n) endfn\n\
let limit: I32 be 1i32 endlet\n\
fn current returns r: I32 do return limit endfn\n";

/// The types and functions of `@app.model`.
const MODEL: &str = "type Positive of I32 where lambda takes {raw: I32} returns ok: Bool do return (Ordered.greater raw 0i32) endlambda endtype\n\
type UserId of U64 endtype\n\
type User of {name: Str id: UserId}\n  \
fn nameLength takes {user: Self} returns n: U64 do return (Str.length user.name) endfn\n\
endtype\n\
type Shape\n  case circle {radius: F64}\n  case square {side: F64}\nendtype\n\
fn idOf takes {user: User} returns r: U64 do let (UserId raw) be user.id endlet return raw endfn\n\
fn rawId takes {id: UserId} returns r: U64 do let (UserId raw) be id endlet return raw endfn\n\
fn echo takes {text: Str} returns r: Str do return text endfn\n\
fn ignore takes {xs: (List Any)} returns r: I32 do return 42i32 endfn\n\
fn positive takes {p: Positive} returns r: Positive do return p endfn\n\
fn radius takes {s: Shape} returns r: F64 do match s case (Shape.circle radius = r) return r case (Shape.square side = x) return x endmatch endfn\n\
fn count takes {xs: (List I32)} returns r: U64 do return (List.length xs) endfn\n\
fn table takes {d: (Dict Str I32)} returns r: (Dict Str I32) do return d endfn\n";

/// A module that imports an operation interface of `@std.io`.
const IO: &str = "use @std.io.StdoutText\n\
fn quiet returns r: I32 do return 7i32 endfn\n";

/// The project with `@app.math`, `@app.model`, and `@app.io`.
fn project(label: &str) -> TempDir {
    TempDir::project(
        label,
        LIBRARY,
        &[
            ("src/app/math.vib", MATH),
            ("src/app/model.vib", MODEL),
            ("src/app/io.vib", IO),
        ],
    )
}

fn captured(tree: &TempDir) -> WorkspaceCapture {
    WorkspaceCapture::capture(tree.path(), Discovery::Exact)
}

/// `eval` of `subject` on `arguments` over `capture`, under `limits`.
fn run(
    capture: &WorkspaceCapture,
    subject: &str,
    arguments: &[&str],
    limits: Limits,
) -> EvalResult {
    let arguments = arguments
        .iter()
        .map(|argument| (*argument).to_owned())
        .collect::<Vec<_>>();
    let expectations = Expectations::default();
    eval(
        capture,
        &EvalRequest {
            subject,
            arguments: &arguments,
            expectations: &expectations,
        },
        limits,
    )
}

/// The `@value.v2` document of `value` at the type `info`.
fn document(info: &str, value: &str) -> String {
    format!("{{format = @value.v2 typeInfo = {info} value = {value}}}")
}

/// The type of the parameter `position` of the function `qualified`, and
/// its `@type.v2` encoding, read from the check of `capture`.
fn parameter(
    capture: &WorkspaceCapture,
    qualified: &str,
    position: usize,
) -> (Type, String) {
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    let result = check.check().expect("a check");
    assert!(!check.has_errors(), "{:?}", check.diagnostics());
    let set = result.module_set().expect("a module set");
    let index = result
        .functions()
        .iter()
        .find_map(|(name, index)| (name == qualified).then_some(*index))
        .expect("the function");
    let function = set.functions().get(index).expect("a function");
    let Type::Fn(signature) = function.signature.type_info() else {
        panic!("{qualified} is a fn");
    };
    let ty = signature
        .parameters
        .get(position)
        .expect("a parameter")
        .clone();
    let text = encode_type(&ty).expect("an encoding");
    (ty, text)
}

/// The canonical value text of a result that is a value.
fn value(result: &EvalResult) -> &str {
    match &result.outcome {
        EvalOutcome::Value { value, .. } => value,
        other => panic!("a value was expected: {other:?}"),
    }
}

/// Whether `result` is invalid input.
fn invalid(result: &EvalResult) -> bool {
    matches!(result.outcome, EvalOutcome::InvalidInput(_)) && result.revision.is_none()
}

/// V2-TOOL-eval-scalar: the result is the `@value.v2` text of `42i32`, and
/// the subject is the function's identity, against the captured revision.
#[test]
fn a_scalar_argument_is_called_and_its_result_shown() {
    let tree = project("eval-scalar");
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.double",
        &[&document("@i32", "21i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::Value { subject, value } = &result.outcome else {
        panic!("{result:?}");
    };
    assert_eq!(value, "{format = @value.v2 typeInfo = @i32 value = 42i32}");
    assert_eq!(subject.kind, "@fn");
    assert!(subject.canonical.starts_with("sha256:"), "{subject:?}");
    assert_eq!(result.revision.as_deref(), capture.revision());
}

/// Positions of "an argument decodes against its parameter type": a scalar,
/// a string, a record, a wrapper with `where`, a variant with payload, a
/// list, and a dict, each decoded and called.
#[test]
fn each_kind_of_argument_decodes_against_its_parameter() {
    let tree = project("eval-kinds");
    let capture = captured(&tree);
    let (_, text) = parameter(&capture, "app.model.echo", 0);
    let result = run(
        &capture,
        "@app.model.echo",
        &[&document(&text, "\"a\\\"b\"")],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document(&text, "\"a\\\"b\""));

    let (_, user) = parameter(&capture, "app.model.idOf", 0);
    let (_, id) = parameter(&capture, "app.model.rawId", 0);
    let record = format!(
        "{{kind = @record typeInfo = {user} fields = {{name = \"a\" id = {{kind = @wrapper typeInfo = {id} value = 1u64}}}}}}"
    );
    let result = run(
        &capture,
        "@app.model.idOf",
        &[&document(&user, &record)],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document("@u64", "1u64"));

    let (_, positive) = parameter(&capture, "app.model.positive", 0);
    let wrapped = format!("{{kind = @wrapper typeInfo = {positive} value = 5i32}}");
    let result = run(
        &capture,
        "@app.model.positive",
        &[&document(&positive, &wrapped)],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document(&positive, &wrapped));

    let (_, shape) = parameter(&capture, "app.model.radius", 0);
    let circle = format!(
        "{{kind = @enum typeInfo = {shape} variant = @circle payload = {{radius = 1.5f64}}}}"
    );
    let result = run(
        &capture,
        "@app.model.radius",
        &[&document(&shape, &circle)],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document("@f64", "1.5f64"));

    let list = "{kind = @list values = [1i32 2i32 3i32]}";
    let info = "{kind = @list arguments = [@i32]}";
    let result = run(
        &capture,
        "@app.model.count",
        &[&document(info, list)],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document("@u64", "3u64"));

    let (_, dict) = parameter(&capture, "app.model.table", 0);
    let entries = "{kind = @dict entries = [{kind = @tuple values = [\"a\" 1i32]} {kind = @tuple values = [\"b\" 2i32]}]}";
    let result = run(
        &capture,
        "@app.model.table",
        &[&document(&dict, entries)],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document(&dict, entries));
}

/// The negative positions: a wrong width, a refuted `where`, a wrong
/// variant, a wrong field, a missing argument, a `typeInfo` that is not the
/// parameter's, and a text that is not a document are each invalid input,
/// with no snapshot and nothing evaluated.
#[test]
fn an_argument_that_does_not_decode_is_invalid_input() {
    let tree = project("eval-against");
    let capture = captured(&tree);
    let refused = |subject: &str, arguments: &[&str]| {
        let result = run(&capture, subject, arguments, EVAL_LIMITS);
        assert!(invalid(&result), "{subject} {arguments:?}: {result:?}");
    };
    // Widths: a value of another width, and one past its width.
    refused("@app.math.double", &[&document("@i32", "21i64")]);
    refused("@app.math.double", &[&document("@u8", "1u8")]);
    refused("@app.math.double", &[&document("@i32", "3000000000i32")]);
    // A `typeInfo` that is not the parameter's.
    refused("@app.math.double", &[&document("@i64", "21i64")]);
    // Not a document.
    refused("@app.math.double", &["21i32"]);
    refused(
        "@app.math.double",
        &["{format = @type.v2 typeInfo = @i32 value = 21i32}"],
    );
    // A missing argument, and one too many.
    refused("@app.math.sum", &[&document("@i32", "1i32")]);
    refused(
        "@app.math.double",
        &[&document("@i32", "1i32"), &document("@i32", "1i32")],
    );
    // A refuted `where`.
    let (_, positive) = parameter(&capture, "app.model.positive", 0);
    let zero = format!("{{kind = @wrapper typeInfo = {positive} value = 0i32}}");
    refused("@app.model.positive", &[&document(&positive, &zero)]);
    // A wrong variant, and a payload with a wrong field.
    let (_, shape) = parameter(&capture, "app.model.radius", 0);
    let triangle = format!(
        "{{kind = @enum typeInfo = {shape} variant = @triangle payload = {{radius = 1.5f64}}}}"
    );
    refused("@app.model.radius", &[&document(&shape, &triangle)]);
    let wrong = format!(
        "{{kind = @enum typeInfo = {shape} variant = @circle payload = {{side = 1.5f64}}}}"
    );
    refused("@app.model.radius", &[&document(&shape, &wrong)]);
    // A record with a wrong field.
    let (_, user) = parameter(&capture, "app.model.idOf", 0);
    let (_, id) = parameter(&capture, "app.model.rawId", 0);
    let record = format!(
        "{{kind = @record typeInfo = {user} fields = {{nom = \"a\" id = {{kind = @wrapper typeInfo = {id} value = 1u64}}}}}}"
    );
    refused("@app.model.idOf", &[&document(&user, &record)]);
    // A dict whose keys are not in order.
    let (_, dict) = parameter(&capture, "app.model.table", 0);
    let entries = "{kind = @dict entries = [{kind = @tuple values = [\"b\" 2i32]} {kind = @tuple values = [\"a\" 1i32]}]}";
    refused("@app.model.table", &[&document(&dict, entries)]);
}

/// The decoder checks the `typeInfo` against the parameter before it reads
/// the value, and an invariant after it has read it.
#[test]
fn the_decoder_checks_the_type_then_the_value_then_the_invariant() {
    let tree = project("eval-decoder");
    let capture = captured(&tree);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    let set = check
        .check()
        .and_then(|result| result.module_set())
        .expect("a set");
    let decoded =
        decode_argument(set, &document("@i32", "7i32"), &Type::I32, EVAL_LIMITS);
    assert_eq!(decoded, Ok(vibra_ir::Value::I32(7)));
    let Err(ArgumentRefusal::Invalid(reason)) =
        decode_argument(set, &document("@i64", "7i64"), &Type::I32, EVAL_LIMITS)
    else {
        panic!("a typeInfo that is not the parameter's is refused");
    };
    assert!(reason.contains("typeInfo"), "{reason}");
    let (positive, text) = parameter(&capture, "app.model.positive", 0);
    let zero = document(
        &text,
        &format!("{{kind = @wrapper typeInfo = {text} value = 0i32}}"),
    );
    assert!(matches!(
        decode_argument(set, &zero, &positive, EVAL_LIMITS),
        Err(ArgumentRefusal::Invalid(_))
    ));
}

/// V2-TOOL-eval-arg-labelled-default: the labelled parameter takes its
/// default, `3i32`.
#[test]
fn a_labelled_parameter_takes_its_default() {
    let tree = project("eval-default");
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.scaled",
        &[&document("@i32", "2i32")],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document("@i32", "5i32"));
}

/// A generic subject, a `proc`, a member, a type, a module value, an
/// unknown atom, and a position are invalid input.
#[test]
fn only_a_top_level_fn_without_type_parameters_is_a_subject() {
    let tree = project("eval-subjects");
    let capture = captured(&tree);
    for (subject, arguments) in [
        ("@app.math.first", vec![document("@i32", "1i32")]),
        ("@app.math.work", Vec::new()),
        ("@app.model.User.nameLength", Vec::new()),
        ("@app.model.User", Vec::new()),
        ("@app.math.limit", Vec::new()),
        ("@app.math.missing", Vec::new()),
        ("src/app/math.vib:3", Vec::new()),
    ] {
        let arguments = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        let result = run(&capture, subject, &arguments, EVAL_LIMITS);
        assert!(invalid(&result), "{subject}: {result:?}");
    }
}

/// Q24: a true bare `requires` admits the evaluation; a false one is
/// `@contract.refuted` at the predicate and nothing runs.
#[test]
fn the_call_boundary_discharges_a_bare_requires() {
    let tree = project("eval-requires");
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.half",
        &[&document("@i32", "2i32")],
        EVAL_LIMITS,
    );
    assert_eq!(value(&result), document("@i32", "2i32"));
    let result = run(
        &capture,
        "@app.math.half",
        &[&document("@i32", "0i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::Diagnostics {
        diagnostics,
        reached,
        unknown,
    } = &result.outcome
    else {
        panic!("{result:?}");
    };
    let [refuted] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    let predicate = "Ordered.greater(n 0i32)";
    let start = MATH
        .find(&format!("requires {predicate}"))
        .expect("the predicate")
        + "requires ".len();
    assert_eq!(refuted.code(), DiagnosticCode::ContractRefuted);
    assert_eq!(refuted.source_id(), Some("src/app/math.vib"));
    assert_eq!(
        (refuted.primary_span().start(), refuted.primary_span().end()),
        (start, start + predicate.len())
    );
    assert!(reached.is_empty());
    assert!(!unknown);
    assert_eq!(result.revision.as_deref(), capture.revision());
}

/// Q24: a discharge a limit stops is `@tool.limitExceeded` at the
/// predicate, unknown, with `compileTimeReductions` reached, and nothing
/// runs.
#[test]
fn a_discharge_stopped_by_a_limit_is_unknown() {
    let mut chain = String::from(
        "fn f0 takes {x: I32} returns r: Bool do return (Ordered.greater x 0i32) endfn\n",
    );
    for level in 1..=30 {
        let below = level - 1;
        chain.push_str(&format!(
            "fn f{level} takes {{x: I32}} returns r: Bool do return (Bool.and f({below} x) f({below} x)) endfn\n"
        ));
    }
    chain.push_str(
        "fn heavy takes {n: I32} returns r: I32 requires (f30 n) do return n endfn\n",
    );
    let tree =
        TempDir::project("eval-heavy", LIBRARY, &[("src/app/heavy.vib", &chain)]);
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.heavy.heavy",
        &[&document("@i32", "1i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::Diagnostics {
        diagnostics,
        reached,
        unknown,
    } = &result.outcome
    else {
        panic!("{result:?}");
    };
    let [limit] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    let start =
        chain.find("requires f30(n)").expect("the predicate") + "requires ".len();
    assert_eq!(limit.code(), DiagnosticCode::ToolLimitExceeded);
    assert_eq!(
        (limit.primary_span().start(), limit.primary_span().end()),
        (start, start + "f30(n)".len())
    );
    assert_eq!(reached, &["compileTimeReductions".to_owned()]);
    assert!(unknown);
}

/// Q24: a bare `requires` of an accepted declaration is certified, so the
/// discharge at the call boundary is an evaluation and is never
/// `@contract.unproved`. A predicate outside the fragment does not check:
/// the subject's workspace answers `@contract.unsupportedPredicate` at the
/// call the checker does not read, and nothing is evaluated.
#[test]
fn a_requires_outside_the_fragment_does_not_check() {
    let source = "fn f takes {xs: (List I32)} returns r: I32 requires match (Iter.collect xs) case [] true case _ false endmatch do return 1i32 endfn\n";
    let tree =
        TempDir::project("eval-unsupported", LIBRARY, &[("src/app/main.vib", source)]);
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.main.f",
        &[&document(
            "{kind = @list arguments = [@i32]}",
            "{kind = @list values = [1i32]}",
        )],
        EVAL_LIMITS,
    );
    let EvalOutcome::Diagnostics {
        diagnostics,
        reached,
        unknown,
    } = &result.outcome
    else {
        panic!("{result:?}");
    };
    let start = source.find("Iter.collect(xs)").expect("the call");
    assert_eq!(
        diagnostics
            .iter()
            .map(|diagnostic| (
                diagnostic.code(),
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end()
            ))
            .collect::<Vec<_>>(),
        [(
            DiagnosticCode::ContractUnsupportedPredicate,
            start,
            start + "Iter.collect(xs)".len()
        )]
    );
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code() != DiagnosticCode::ContractUnproved)
    );
    assert!(reached.is_empty());
    assert!(!unknown);
    assert_eq!(result.revision.as_deref(), capture.revision());
}

/// V2-TOOL-eval-check-error: a workspace whose check has an error is
/// `@command.diagnostics` with that error, and no value.
#[test]
fn a_workspace_that_does_not_check_is_not_evaluated() {
    let tree = TempDir::project(
        "eval-check-error",
        LIBRARY,
        &[
            ("src/app/math.vib", MATH),
            (
                "src/app/broken.vib",
                "fn bad returns r: I32 do return \"x\" endfn\n",
            ),
        ],
    );
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.double",
        &[&document("@i32", "1i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::Diagnostics { diagnostics, .. } = &result.outcome else {
        panic!("{result:?}");
    };
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code()
            == DiagnosticCode::TypeMismatch
            && diagnostic.source_id() == Some("src/app/broken.vib")),
        "{diagnostics:?}"
    );
}

/// Q25: a result type that is not `Encodable` is invalid input; an
/// interface value that holds a function is the observation error, with
/// the result's type.
#[test]
fn a_result_that_cannot_be_shown_is_an_observation_error() {
    let tree = project("eval-observation");
    let capture = captured(&tree);
    assert!(invalid(&run(&capture, "@app.math.adder", &[], EVAL_LIMITS)));
    let result = run(&capture, "@app.math.hidden", &[], EVAL_LIMITS);
    let EvalOutcome::Unobservable {
        subject,
        value_type,
    } = &result.outcome
    else {
        panic!("{result:?}");
    };
    assert_eq!(subject.kind, "@fn");
    assert_eq!(value_type.as_deref(), Some("@any"));
}

/// V2-TOOL-eval-plan-built-not-run: a plan built from a `proc` is held, not
/// run. The evaluation starts no invocation, so no `await` ran; it has no
/// host context, so no host call could be made.
#[test]
fn a_plan_is_built_and_never_run() {
    let tree = project("eval-plan");
    let capture = captured(&tree);
    let result = run(&capture, "@app.math.planned", &[], EVAL_LIMITS);
    assert!(
        matches!(&result.outcome, EvalOutcome::Unobservable { value_type, .. }
            if value_type.as_deref() == Some("@any")),
        "{result:?}"
    );
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    let result = check.check().expect("a check");
    let set = result.module_set().expect("a set");
    let index = result
        .functions()
        .iter()
        .find_map(|(name, index)| (name == "app.math.built").then_some(*index))
        .expect("built");
    let call = vibra_ir::Expr::Call {
        target: vibra_ir::CallTarget::Direct {
            function: index,
            type_arguments: Vec::new(),
        },
        arguments: vibra_ir::Arguments {
            positional: Vec::new(),
            labelled: Vec::new(),
        },
    };
    let execution =
        vibra_interp::evaluate_observed(set, &call, &[], EVAL_LIMITS).expect("a value");
    assert_eq!(execution.canonical, document("@i32", "1i32"));
    assert_eq!(execution.instrumentation.invocation_count, 0);
}

/// V2-TOOL-eval-reductions-limit: a function that recurses without end in
/// tail position reaches `evalReductions`, unknown, with the limit's one
/// diagnostic and no location.
#[test]
fn a_reached_reduction_limit_is_unknown() {
    let tree = project("eval-spin");
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.spin",
        &[&document("@i32", "1i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::Diagnostics {
        diagnostics,
        reached,
        unknown,
    } = &result.outcome
    else {
        panic!("{result:?}");
    };
    let [limit] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    assert_eq!(limit.code(), DiagnosticCode::ToolLimitExceeded);
    assert_eq!(limit.source_id(), None);
    assert_eq!(reached, &[EVAL_REDUCTIONS.to_owned()]);
    assert!(unknown);
}

/// V2-TOOL-eval-memory-exhausted: a list built without bound in non-tail
/// recursion exhausts the memory budget.
#[test]
fn memory_exhaustion_is_reported() {
    let tree = project("eval-grow");
    let capture = captured(&tree);
    let result = run(
        &capture,
        "@app.math.grow",
        &[&document("@i32", "1i32")],
        EVAL_LIMITS,
    );
    let EvalOutcome::MemoryExhausted(diagnostic) = &result.outcome else {
        panic!("{result:?}");
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::RuntimeMemoryExhausted);
}

/// V2-TOOL-eval-fresh-snapshot and V2-TOOL-eval-value-changed-between-calls:
/// each call takes its own capture; two calls over one tree agree, and a
/// changed module value is seen by the next call, under a new revision.
#[test]
fn each_call_runs_against_a_fresh_snapshot() {
    let tree = project("eval-fresh");
    let first = captured(&tree);
    let second = captured(&tree);
    let one = run(&first, "@app.math.current", &[], EVAL_LIMITS);
    let two = run(&second, "@app.math.current", &[], EVAL_LIMITS);
    assert_eq!(value(&one), document("@i32", "1i32"));
    assert_eq!(value(&one), value(&two));
    assert_eq!(one.revision, two.revision);
    tree.write(
        "src/app/math.vib",
        &MATH.replace("let limit: I32 be 1i32", "let limit: I32 be 2i32"),
    );
    let third = run(&captured(&tree), "@app.math.current", &[], EVAL_LIMITS);
    assert_eq!(value(&third), document("@i32", "2i32"));
    assert_ne!(third.revision, one.revision);
    assert!(third.revision.is_some());
}

/// What reaches a host: a context, a driver, startup, or a world.
const HOST_REACH: [&str; 7] = [
    "vibra_host::broker",
    "vibra_host::driver",
    "vibra_host::startup",
    "vibra_host::world",
    "vibra_host::system",
    "Context::new",
    "Context::for_world",
];

/// The code of the engine module `name`: `src/<name>.rs` and every file
/// below `src/<name>/`, with comment lines left out.
fn module_code(name: &str) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let file = source.join(format!("{name}.rs"));
    if file.is_file() {
        files.push(file);
    }
    let mut directories = vec![source.join(name)];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    assert!(!files.is_empty(), "the module {name} has code");
    files
        .iter()
        .flat_map(|path| {
            fs::read_to_string(path)
                .expect("readable source")
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .map(|line| format!("{line}\n"))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether `name` is an engine module: `src/<name>.rs` or `src/<name>/`.
fn is_module(name: &str) -> bool {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    source.join(format!("{name}.rs")).is_file() || source.join(name).is_dir()
}

/// The `pub use` statement of `src/lib.rs` that re-exports `name`, which a
/// `crate::<name>` path reaches.
fn reexport(name: &str) -> String {
    module_code("lib")
        .split(';')
        .map(str::trim)
        .find(|statement| {
            statement.starts_with("pub use")
                && statement
                    .split(|character: char| {
                        !(character.is_alphanumeric() || character == '_')
                    })
                    .any(|word| word == name)
        })
        .unwrap_or_else(|| {
            panic!("`crate::{name}` is neither a module nor a re-export")
        })
        .to_owned()
}

/// The engine modules `code` names, as `crate::<name>`.
fn named_modules(code: &str) -> Vec<String> {
    code.match_indices("crate::")
        .filter_map(|(at, prefix)| {
            let rest = code.get(at + prefix.len()..)?;
            let end = rest
                .find(|character: char| {
                    !(character.is_alphanumeric() || character == '_')
                })
                .unwrap_or(rest.len());
            let name = rest.get(..end)?;
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

/// A payload record has a VIBON record form, so no field of the `eval`
/// payload is named by a reserved word.
#[test]
fn no_field_of_the_eval_payload_is_a_reserved_word() {
    let mut names = crate::query_effects::property_names(include_str!(
        "../../../vibra-schema/schemas/v2/payloads/eval.json"
    ));
    names.sort();
    names.dedup();
    assert_eq!(names, ["observationError", "subject", "value"]);
    let reserved = names
        .iter()
        .filter(|name| vibra_syntax::is_reserved_word(name))
        .collect::<Vec<_>>();
    assert!(reserved.is_empty(), "reserved field names: {reserved:?}");
}

/// ATK-eval-no-host-context: `eval` of a function whose module imports
/// `@std.io` constructs no host context. `eval` and every engine module it
/// reaches, through `crate::` paths followed to their end, a re-export of
/// `src/lib.rs` to the statement that makes it and the module it names,
/// name no context, driver, startup, or world of the host: `run` and the
/// test runner, which do, are out of its reach; and the evaluation answers.
#[test]
fn atk_eval_no_host_context() {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec!["eval".to_owned()];
    let mut found = Vec::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let code = if is_module(&name) {
            module_code(&name)
        } else {
            let statement = reexport(&name);
            let head = statement
                .trim_start_matches("pub use")
                .trim()
                .split("::")
                .next()
                .unwrap_or_default()
                .to_owned();
            if is_module(&head) {
                pending.push(head);
            }
            statement
        };
        for reach in HOST_REACH {
            if code.contains(reach) {
                found.push(format!("{name} names {reach}"));
            }
        }
        pending.extend(named_modules(&code));
    }
    assert!(
        seen.contains("query") && seen.contains("semantic"),
        "{seen:?}"
    );
    assert!(
        !seen.contains("run") && !seen.contains("test_runner"),
        "{seen:?}"
    );
    assert!(found.is_empty(), "{found:?}");
    let tree = project("eval-io");
    let result = run(&captured(&tree), "@app.io.quiet", &[], EVAL_LIMITS);
    assert_eq!(value(&result), document("@i32", "7i32"));
}

#[test]
fn ingress_checks_each_interface_payload_before_calling_the_body() {
    let tree = project("eval-ingress");
    let capture = captured(&tree);
    let (list, info) = parameter(&capture, "app.model.ignore", 0);
    let (_, positive) = parameter(&capture, "app.model.positive", 0);
    let held = |raw: &str| {
        let wrapper =
            format!("{{kind = @wrapper typeInfo = {positive} value = {raw}}}");
        format!(
            "{{kind = @interface held = {}}}",
            document(&positive, &wrapper)
        )
    };
    let input = |last: &str| {
        document(
            &info,
            &format!(
                "{{kind = @list values = [{} {}]}}",
                held("1i32"),
                held(last)
            ),
        )
    };
    let check =
        check_snapshot(capture.snapshot().unwrap(), None, &Expectations::default());
    let set = check.check().unwrap().module_set().unwrap();
    let call = |arg: &str| run(&capture, "@app.model.ignore", &[arg], EVAL_LIMITS);
    let good = input("2i32");
    for bad in [
        input("0i32"),
        input("2i64"),
        good.replace("@app.model.Positive", "@app.model.UserId"),
    ] {
        assert!(invalid(&call(&bad)), "{bad}");
    }
    assert!(matches!(
        decode_argument(
            set,
            &good,
            &list,
            Limits {
                reductions: 1,
                ..EVAL_LIMITS
            }
        ),
        Err(ArgumentRefusal::Limit(vibra_interp::Limit::Reductions))
    ));
    assert_eq!(value(&call(&good)), document("@i32", "42i32"));
}
