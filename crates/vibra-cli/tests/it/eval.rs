//! `vibra eval` (`docs/spec/05-tooling.md`, "Program arguments, execution
//! and evaluation" and "Limits"; Q23 to Q26): each outcome's envelope, its
//! exit code, its limits, and its human report. Every envelope is checked
//! against the published schema by [`envelope_in`].

use serde_json::json;

use crate::support::{LIBRARY, TempDir, codes, envelope_in, run_in};

/// The module `@app.math`.
const MATH: &str = "fn double takes {n: I32} returns r: I32 do return (I32.add n n) endfn\n\
fn half takes {n: I32} returns r: I32 requires (Ordered.greater n 0i32) do return n endfn\n\
fn hidden returns r: Any do return double endfn\n\
fn spin takes {n: I32} returns r: I32 do return (spin n) endfn\n\
fn grow takes {n: I32} returns r: (List I32) do return (List.append (grow n) n) endfn\n";

fn tree(name: &str) -> TempDir {
    TempDir::project(name, LIBRARY, &[("src/app/math.vib", MATH)])
}

/// `D(@i32, n)`.
fn int(n: i32) -> String {
    format!("{{format = @value.v2 typeInfo = @i32 value = {n}i32}}")
}

fn eval(tree: &TempDir, subject: &str, arguments: &[&str]) -> (i32, serde_json::Value) {
    let mut line = vec!["--format", "json", "eval", subject];
    for argument in arguments {
        line.extend(["--arg", argument]);
    }
    envelope_in(tree.path(), &line)
}

/// A shown result is `@command.ok`, exit 0, with the subject's identity,
/// the canonical value, and the snapshot's revision.
#[test]
fn a_shown_result_is_ok() {
    let tree = tree("eval-cli-ok");
    let (code, document) = eval(&tree, "@app.math.double", &[&int(21)]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "eval");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert!(document["workspaceRevision"].is_string(), "{document}");
    assert_eq!(document["payload"]["subject"]["kind"], "@fn");
    assert_eq!(
        document["payload"]["value"],
        "{format = @value.v2 typeInfo = @i32 value = 42i32}"
    );
    assert_eq!(document["payload"]["observationError"], json!(null));
    assert_eq!(document["limits"]["complete"], true);
}

/// A result that cannot be shown is `@command.ok` with the observation
/// error and no diagnostic.
#[test]
fn a_result_that_cannot_be_shown_is_an_observation_error() {
    let tree = tree("eval-cli-observation");
    let (code, document) = eval(&tree, "@app.math.hidden", &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(document["payload"]["value"], json!(null));
    assert_eq!(
        document["payload"]["observationError"],
        json!({"code": "@tool.unsupportedValue", "type": "@any", "origin": null})
    );
}

/// A subject or an argument that is not one is invalid input, exit 2, with
/// no revision, no diagnostic, and the empty payload.
#[test]
fn a_bad_subject_or_argument_is_invalid_input() {
    let tree = tree("eval-cli-invalid");
    for (subject, arguments) in [
        ("@app.math.double", vec!["21i32".to_owned()]),
        (
            "@app.math.double",
            vec!["{format = @value.v2 typeInfo = @i64 value = 21i64}".to_owned()],
        ),
        ("@app.math.double", Vec::new()),
        ("@app.math.missing", Vec::new()),
        ("not a subject", Vec::new()),
    ] {
        let arguments = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        let (code, document) = eval(&tree, subject, &arguments);
        assert_eq!(code, 2, "{subject} {arguments:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput");
        assert_eq!(document["workspaceRevision"], json!(null));
        assert_eq!(document["diagnostics"], json!([]));
        assert_eq!(document["payload"], json!({}));
    }
}

/// A refuted bare `requires` is `@contract.refuted`, exit 1, status
/// refuted, with the empty payload.
#[test]
fn a_refuted_requires_is_diagnostics() {
    let tree = tree("eval-cli-refuted");
    let (code, document) = eval(&tree, "@app.math.half", &[&int(0)]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "refuted");
    assert_eq!(codes(&document), ["@contract.refuted"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        "src/app/math.vib"
    );
    assert_eq!(document["payload"], json!({}));
}

/// A reached reduction limit is `@tool.limitExceeded` with no location,
/// status unknown, `["evalReductions"]`, incomplete.
#[test]
fn a_reached_reduction_limit_is_unknown() {
    let tree = tree("eval-cli-reductions");
    let (code, document) = eval(&tree, "@app.math.spin", &[&int(1)]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "unknown");
    assert_eq!(codes(&document), ["@tool.limitExceeded"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        json!(null)
    );
    assert_eq!(document["limits"]["reached"], json!(["evalReductions"]));
    assert_eq!(document["limits"]["complete"], false);
}

/// V2-TOOL-eval-requires-exhausted (Q24): a bare `requires` whose
/// evaluation needs more than 10,000,000 reductions is stopped by the
/// compile-time reduction limit, `@tool.limitExceeded` at the predicate,
/// status unknown, exactly `["compileTimeReductions"]`, incomplete; the
/// call's own limit, `evalReductions`, is not reached.
#[test]
fn a_discharge_stopped_by_its_limit_names_compile_time_reductions() {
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
    let tree = TempDir::project(
        "eval-cli-discharge",
        LIBRARY,
        &[("src/app/heavy.vib", &chain)],
    );
    let (code, document) = eval(&tree, "@app.heavy.heavy", &[&int(1)]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "unknown");
    assert_eq!(codes(&document), ["@tool.limitExceeded"]);
    let start =
        chain.find("requires f30(n)").expect("the predicate") + "requires ".len();
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "src/app/heavy.vib");
    assert_eq!(span["start"], start);
    assert_eq!(span["end"], start + "f30(n)".len());
    assert_eq!(
        document["limits"]["reached"],
        json!(["compileTimeReductions"])
    );
    assert_eq!(document["limits"]["complete"], false);
    assert_eq!(document["payload"], json!({}));
}

/// Memory exhaustion is `@runtime.memoryExhausted`,
/// `@command.operationalFailure`, exit 3, `["memory"]`.
#[test]
fn memory_exhaustion_is_an_operational_failure() {
    let tree = tree("eval-cli-memory");
    let (code, document) = eval(&tree, "@app.math.grow", &[&int(1)]);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(document["status"], "unknown");
    assert_eq!(codes(&document), ["@runtime.memoryExhausted"]);
    assert_eq!(document["limits"]["reached"], json!(["memory"]));
    assert_eq!(document["limits"]["complete"], false);
}

/// A workspace that does not check is `@command.diagnostics` with its
/// error and the empty payload.
#[test]
fn a_workspace_that_does_not_check_is_diagnostics() {
    let tree = TempDir::project(
        "eval-cli-check",
        LIBRARY,
        &[
            ("src/app/math.vib", MATH),
            (
                "src/app/bad.vib",
                "fn bad returns r: I32 do return true endfn\n",
            ),
        ],
    );
    let (code, document) = eval(&tree, "@app.math.double", &[&int(1)]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(codes(&document), ["@type.mismatch"]);
    assert_eq!(document["payload"], json!({}));
}

/// The human report writes the value on standard output.
#[test]
fn the_human_report_writes_the_value() {
    let tree = tree("eval-cli-human");
    let argument = int(21);
    let outcome = run_in(
        tree.path(),
        &["eval", "@app.math.double", "--arg", &argument],
    );
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert!(
        outcome
            .stdout
            .contains("{format = @value.v2 typeInfo = @i32 value = 42i32}"),
        "{}",
        outcome.stdout
    );
}

/// The module of RB-16 (`evidence/review-breadth.md`): `g0` to `g19`, each
/// calling the one before twice; `once18` and `once19`, which call `g18` and
/// `g19` once; `Slow17`, whose invariant calls `g17`; and `one17`,
/// `three17`, and `four17`, which take one, three, and four of it.
fn slow_module() -> String {
    let mut text = String::from(
        "fn g0 takes {n: I32} returns r: Bool do return (Ordered.less 0i32 n) endfn\n",
    );
    for level in 1..20 {
        text.push_str(&format!(
            "fn g{level} takes {{n: I32}} returns r: Bool do return (Bool.and g({previous} n) g({previous} n)) endfn\n",
            previous = level - 1
        ));
    }
    text.push_str(
        "fn once18 takes {n: I32} returns r: Bool do return (g18 n) endfn\n\
fn once19 takes {n: I32} returns r: Bool do return (g19 n) endfn\n\
type Slow17 of I32 where lambda takes {raw: I32} returns ok: Bool do return (g17 raw) endlambda endtype\n\
fn one17 takes {a: Slow17} returns r: Bool do return true endfn\n\
fn three17 takes {a: Slow17 b: Slow17 c: Slow17} returns r: Bool do return true endfn\n\
fn four17 takes {a: Slow17 b: Slow17 c: Slow17 d: Slow17} returns r: Bool do return true endfn\n",
    );
    text
}

/// RB-16, `V2-TOOL-fix-eval-one-budget`: the check of every argument and the
/// call of one `eval` draw on one budget of 10,000,000 reductions (chapter
/// 05: "`m1Default` allows an `eval` 10,000,000 reductions"; Q26). The
/// review's four command lines: `once18` fits and `once19` does not, so
/// `g18` costs more than 5,000,000 reductions and `g17` more than
/// 2,500,000; `three17` checks the invariant of `Slow17` six times, once as
/// each argument is decoded and once as the call takes it, and reaches the
/// limit, as `four17` does; `one17`, two checks of one argument and its
/// call, stays under it and is accepted.
#[test]
fn every_argument_and_the_call_draw_on_one_budget() {
    let module = slow_module();
    let tree =
        TempDir::project("eval-one-budget", LIBRARY, &[("src/app/m.vib", &module)]);
    let (code, signature) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            "@app.m.one17",
            "--include",
            "signature",
        ],
    );
    assert_eq!(code, 0, "{signature}");
    let parameter = &signature["payload"]["metadata"]["signature"]["declaration"]["value"]
        ["typeInfo"]["parameters"][0];
    let seed = parameter["seed"].as_str().expect("the type's seed");
    let slow = format!(
        "{{kind = @declared path = @app.m.Slow17 seed = \"{seed}\" arguments = []}}"
    );
    let value = format!(
        "{{format = @value.v2 typeInfo = {slow} value = {{kind = @wrapper typeInfo = {slow} value = 1i32}}}}"
    );
    let one = int(1);
    let limited = |subject: &str, arguments: &[&str]| {
        let (code, document) = eval(&tree, subject, arguments);
        assert_eq!(code, 1, "{subject}: {document}");
        assert_eq!(document["status"], "unknown", "{subject}");
        assert_eq!(codes(&document), ["@tool.limitExceeded"], "{subject}");
        assert_eq!(
            document["limits"]["reached"],
            json!(["evalReductions"]),
            "{subject}"
        );
        assert_eq!(document["limits"]["complete"], false, "{subject}");
    };
    let accepted = |subject: &str, arguments: &[&str]| {
        let (code, document) = eval(&tree, subject, arguments);
        assert_eq!(code, 0, "{subject}: {document}");
        assert_eq!(document["result"], "@command.ok", "{subject}");
        assert_eq!(document["limits"]["reached"], json!([]), "{subject}");
    };
    accepted("@app.m.once18", &[&one]);
    limited("@app.m.once19", &[&one]);
    limited("@app.m.three17", &[&value, &value, &value]);
    limited("@app.m.four17", &[&value, &value, &value, &value]);
    accepted("@app.m.one17", &[&value]);
}

/// The module `@app.temp` of Q23's round trip: `Celsius` wraps an `F64`,
/// and `toF` reads it by its pattern and converts it to Fahrenheit.
const TEMP: &str = "type Celsius of F64 endtype\n\
fn toF takes {c: Celsius} returns f: F64 do match c case (Celsius raw) return (F64.add (F64.mul raw 1.8f64) 32.0f64) endmatch endfn\n";

/// The step 38 guide's row "eval and query round trip" (Q23: "the two
/// commands an agent runs"): `query @app.temp.toF --include signature`
/// answers the parameter's type with its seed; copied into the `typeInfo`
/// of the argument of `eval`, the argument decodes and the result is the
/// value, 21.5 degrees Celsius as 70.7 degrees Fahrenheit.
#[test]
fn the_signature_query_gives_the_argument_of_eval() {
    let tree =
        TempDir::project("eval-round-trip", LIBRARY, &[("src/app/temp.vib", TEMP)]);
    let (code, signature) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            "@app.temp.toF",
            "--include",
            "signature",
        ],
    );
    assert_eq!(code, 0, "{signature}");
    let parameter = &signature["payload"]["metadata"]["signature"]["declaration"]["value"]
        ["typeInfo"]["parameters"][0];
    assert_eq!(parameter["path"], "@app.temp.Celsius", "{parameter}");
    let seed = parameter["seed"]
        .as_str()
        .expect("the parameter type's seed");
    let celsius = format!(
        "{{kind = @declared path = @app.temp.Celsius seed = \"{seed}\" arguments = []}}"
    );
    let argument = format!(
        "{{format = @value.v2 typeInfo = {celsius} value = {{kind = @wrapper typeInfo = {celsius} value = 21.5f64}}}}"
    );
    let (code, document) = eval(&tree, "@app.temp.toF", &[&argument]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(
        document["payload"]["value"],
        "{format = @value.v2 typeInfo = @f64 value = 70.7f64}"
    );
}
