//! The expression root: an `interpret` case on the stepper, observed as the
//! `@value.v2` document of its result.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation", and `docs/spec/07-diagnostics-and-conformance.md`,
//! "Differential execution". The documents here are written by hand, in the
//! canonical form of the encoder, and never taken from a run.

use std::collections::BTreeSet;
use std::path::PathBuf;

use vibra_build::{
    ArchiveProfile, BuildOptions, LinkTools, archive, build_root_program, native_target,
};
use vibra_conformance::differential::{
    self, Executables, Executor, Judged, Observation, Observed, Quota,
    compare_observation, judge, native_root_frame, run_native_root,
};
use vibra_conformance::process::DEFAULT_DEADLINE;
use vibra_conformance::root::{
    Rendering, RootError, frame_observation, held_to, leaves, lowered_root,
    observe_root, result_type, stepper_frame,
};
use vibra_conformance::{Case, Corpus, HandlerError, INTERPRET_BUDGET, Verdict};
use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, Function, Inst, ObjectKind,
    OriginId, Program, ScalarClass, Slot, Terminator, TypeForm, TypeNode, TypeRef,
    verified, verify,
};
use vibra_host::exit::RuntimeEnding;
use vibra_host::root_data::{
    Frame, FrameDiagnostic, FrameDispatch, RootCounters, RootEnding, RootKind,
    RootRecord, decode_frame, encode_frame,
};
use vibra_interp::MemoryBudget;
use vibra_ir::arena::tree::{Node, Tree};
use vibra_ir::arena::{FUNCTION_HEADER, class, kind};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{CheckedProgram, ObservedValue, SourceOrigin, Trap, Type, Value};
use vibra_nexus::entry::{Root, Rooted};
use vibra_nexus::tree::NODE_LIMIT;
use vibra_nexus::{Code, Context, Halt, Step, UNBOUNDED};
use vibra_nexus_eval::Evaluator;
use vibra_types::interpret_program;

use crate::support::{
    NOT_OBSERVED, committed_corpus, rules, scratch_directory, shared_executables,
    unavailable_root, write,
};
use crate::targets::{REFUSED, REFUSED_TYPE, refusing};

const U8_SEVEN: &str = "{format = @value.v2 typeInfo = @u8 value = 7u8}";
const VOID: &str = "{format = @value.v2 typeInfo = @void value = void}";
const STR_WARM: &str = "{format = @value.v2 typeInfo = {kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []} value = \"warm\"}";
const BOOL_TYPE: &str = "{kind = @declared path = @std.bool.Bool seed = \"sha256:4268661a9b49c6b0bb8e217b87210f192a927e613ae076c3286270365f3334c7\" arguments = []}";

/// The document of the `Bool` whose case is `case`.
fn bool_document(case: &str) -> String {
    format!(
        "{{format = @value.v2 typeInfo = {BOOL_TYPE} value = {{kind = @enum typeInfo = \
         {BOOL_TYPE} variant = @{case}}}}}"
    )
}

const LITERAL_SUFFIX: &str = "V2-TYPE-INFER-literal-suffix";
const EXHAUSTED: &str = "V2-RUNTIME-memory-exhausted";

/// A scratch corpus of one `interpret` case `id` whose source is `source`,
/// whose `[expect]` table is `expect`, and whose `result.vibon` is `result`
/// when it has one.
fn scratch(id: &str, source: &str, expect: &str, result: Option<&str>) -> Corpus {
    let base = scratch_directory(id);
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    let directory = format!("cases/RUNTIME/{id}");
    write(
        &base,
        &format!("{directory}/case.toml"),
        &format!(
            "id = \"{id}\"\n\
             rule = \"{id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"interpret\"\n\
             description = \"07-diagnostics-and-conformance.md#differential-execution\"\n\
             \n\
             [inputs]\n\
             source = \"main.vib\"\n\
             entry = '@app.main.main'\n\
             \n\
             [expect]\n\
             {expect}"
        ),
    );
    write(&base, &format!("{directory}/main.vib"), source);
    if let Some(result) = result {
        write(&base, &format!("{directory}/result.vibon"), result);
    }
    Corpus::discover(base.join("cases")).expect("the scratch corpus loads")
}

/// A scratch case that is accepted and declares the document `result`.
fn with_result(id: &str, source: &str, result: &str) -> Corpus {
    let expect = "verdict = \"accepted\"\nresult = \"result.vibon\"\n";
    scratch(id, source, expect, Some(&format!("{result}\n")))
}

fn only(corpus: &Corpus) -> &Case {
    let [case] = corpus.cases() else {
        panic!("the corpus has one case")
    };
    case
}

fn committed(corpus: &Corpus, id: &str) -> Case {
    corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == id)
        .unwrap_or_else(|| panic!("the corpus has `{id}`"))
        .clone()
}

/// What an executor of this process answers for `case`.
fn observe(
    case: &Case,
    executor: Executor,
    quota: Quota,
) -> Result<Observed, HandlerError> {
    let none = Executables::new(PathBuf::new());
    differential::observe(case, executor, quota, &none)
}

/// The observation of the stepper, which ran `case`.
fn ran(case: &Case, quota: Quota) -> Observation {
    match observe(case, Executor::Stepper, quota) {
        Ok(Observed::Observation(observation)) => *observation,
        other => panic!("{} at {quota}: {other:?}", case.manifest().id),
    }
}

/// The reason the stepper gives for refusing `case`, the same at both quotas.
fn refused(case: &Case) -> String {
    let reasons: Vec<String> = Quota::ALL
        .iter()
        .map(|&quota| match observe(case, Executor::Stepper, quota) {
            Ok(Observed::Unavailable(reason)) => reason,
            other => panic!("{} at {quota}: {other:?}", case.manifest().id),
        })
        .collect();
    assert_eq!(reasons[0], reasons[1]);
    let judged = judge(case, Executor::Stepper, observe);
    assert!(
        matches!(&judged, Judged::Unavailable(reason) if *reason == reasons[0]),
        "{judged:?}"
    );
    reasons[0].clone()
}

/// The stepper and the interpreter match `case`, and the stepper's document at
/// both quotas is `document`.
fn matches_document(case: &Case, document: &str) {
    for &quota in Quota::ALL {
        let observation = ran(case, quota);
        assert_eq!(observation.verdict, Verdict::Accepted, "{quota}");
        assert_eq!(observation.host_event, None, "{quota}");
        assert_eq!(observation.diagnostics.as_deref(), Some(&[][..]), "{quota}");
        assert_eq!(
            observation.document.as_deref().map(str::trim_end),
            Some(document),
            "{quota}"
        );
    }
    for executor in [Executor::Interpreter, Executor::Stepper] {
        let judged = judge(case, executor, observe);
        assert!(matches!(judged, Judged::Matched), "{executor}: {judged:?}");
    }
}

#[test]
fn the_literal_suffix_case_matches_on_the_stepper_at_both_quotas() {
    let corpus = committed_corpus();
    let case = committed(&corpus, LITERAL_SUFFIX);
    assert_eq!(
        case.read_file("result.vibon")
            .expect("the document reads")
            .trim_end(),
        U8_SEVEN
    );
    matches_document(&case, U8_SEVEN);
}

#[test]
fn a_bool_a_str_and_a_void_root_match_hand_written_documents() {
    for (id, source, document) in [
        (
            "V2-RUNTIME-root-bool-true",
            "fn main {} r: Bool do return (Bool.true) endfn\n",
            bool_document("true"),
        ),
        (
            "V2-RUNTIME-root-bool-false",
            "fn main {} r: Bool do return (Bool.false) endfn\n",
            bool_document("false"),
        ),
        (
            "V2-RUNTIME-root-str",
            "fn main {} r: Str do return \"warm\" endfn\n",
            STR_WARM.to_owned(),
        ),
        (
            "V2-RUNTIME-root-void",
            "fn main {} r: Void do return void endfn\n",
            VOID.to_owned(),
        ),
    ] {
        let corpus = with_result(id, source, &document);
        matches_document(only(&corpus), &document);
    }
}

/// A root whose value is another than the declared one differs inside the
/// document, at both quotas.
#[test]
fn a_root_of_another_value_differs_inside_the_document() {
    let corpus = with_result(
        "V2-RUNTIME-root-bool-differs",
        "fn main {} r: Bool do return (Bool.false) endfn\n",
        &bool_document("true"),
    );
    let case = only(&corpus);
    for &quota in Quota::ALL {
        let mismatch =
            compare_observation(case, Executor::Stepper, quota, &ran(case, quota))
                .expect("the documents compare")
                .expect("the documents differ");
        assert_eq!(mismatch.difference.path, "value.variant", "{quota}");
    }
    let judged = judge(case, Executor::Stepper, observe);
    assert!(matches!(judged, Judged::Failed(_)), "{judged:?}");
}

/// The lowering refuses the form, and a result type that is not converted is
/// refused before anything runs: each by its own name.
#[test]
fn a_refused_form_and_an_unsupported_result_type_are_named() {
    let source =
        format!("fn main {{}} r: U8 do {REFUSED} return 7u8 endfn{REFUSED_TYPE}");
    let checked = program(&source);
    lowered_root(&checked).expect("the source is lowered");
    let error = lowered_root(&refusing(&checked)).expect_err("a refused constant");
    assert!(error.is_unavailable());
    assert_eq!(error.to_string(), "not lowered: other literal");

    // `Never` is not converted, so neither is a result that holds it, though
    // the program lowers.
    let base = scratch_directory("root-not-observed");
    let unconverted =
        Corpus::discover(unavailable_root(&base)).expect("the corpus loads");
    let reason = refused(only(&unconverted));
    assert!(
        reason.starts_with(NOT_OBSERVED) && reason.contains("Never"),
        "{reason}"
    );
}

#[test]
fn variant_tags_and_fields_follow_the_checked_declaration() {
    let checked = program(
        "type Pair = enum {left: {z: U8 a: U8} right: {z: U8 a: U8}}
        fn main {} r: Pair do return (Pair.right a = 1u8 z = 2u8) endfn",
    );
    let rendering = Rendering::of_entry(&checked).expect("renderable");
    let tree = |variant, kind| {
        Tree::new(vec![
            Node::Object {
                kind,
                variant,
                cells: 1..3,
            },
            Node::Scalar {
                class: class::I32,
                bits: 2,
            },
            Node::Scalar {
                class: class::I32,
                bits: 1,
            },
        ])
        .expect("tree")
    };
    for (tag, case) in [(0, "left"), (1, "right")] {
        assert_eq!(
            rendering.value(&tree(tag, kind::VARIANT), &[]),
            Ok(Value::Variant {
                case: case.into(),
                fields: vec![("z".into(), Value::U8(2)), ("a".into(), Value::U8(1))],
            })
        );
    }
    for bad in [
        tree(2, kind::VARIANT),
        tree(0, kind::LIST),
        Tree::new(vec![Node::Object {
            kind: kind::VARIANT,
            variant: 0,
            cells: 1..1,
        }])
        .expect("tree"),
    ] {
        assert!(matches!(
            rendering.value(&bad, &[]),
            Err(RootError::Misfit { .. })
        ));
    }
}

#[test]
fn selected_variants_match_on_both_executors() {
    check_roots(&[
        "V2-TYPE-CONTROL-if-selected-variant",
        "V2-TYPE-NOMINAL-recursive-list",
    ]);
}

#[test]
fn divergence_matches_on_both_executors() {
    check_roots(&["V2-TYPE-CONTROL-never-join"]);
}

#[test]
fn product_branch_proofs_match_on_both_executors() {
    check_roots(&[
        "V2-CONTRACT-where-bare-record-branch",
        "V2-CONTRACT-where-bare-tuple-branch",
    ]);
}

#[test]
fn fallible_invariants_match_on_both_executors() {
    check_roots(&[
        "V2-CONTRACT-where-else-products",
        "V2-CONTRACT-where-else-record-boundary",
    ]);
}

#[test]
fn propagation_matches_on_both_executors() {
    check_roots(&["V2-TYPE-CONTROL-try-call"]);
}

#[test]
fn nested_wrappers_and_widening_match_on_both_executors() {
    check_roots(&[
        "V2-TYPE-NOMINAL-nested-atom",
        "V2-TYPE-INTERFACE-widen-atom",
    ]);
}

/// A private representation is built and unwrapped in its owner. A public
/// representation and an omitted section expose the constructor. Each
/// source formats once and rechecks, and each case is judged on every
/// executor.
#[test]
fn private_representation_matches_on_both_executors() {
    check_roots(&[
        "V2-TYPE-NOMINAL-representation-private-owner",
        "V2-TYPE-NOMINAL-representation-private-owner-read",
        "V2-TYPE-NOMINAL-representation-public-owner",
        "V2-TYPE-NOMINAL-representation-omitted-owner",
    ]);
}

#[test]
fn wrappers_require_one_cell_and_the_checked_representation() {
    let tree = |kind, variant, text: &[&str]| {
        let mut nodes = vec![Node::Object {
            kind,
            variant,
            cells: 1..1 + text.len(),
        }];
        nodes.extend(text.iter().map(|s| Node::Text {
            kind: kind::ATOM,
            text: (*s).into(),
        }));
        Tree::new(nodes).expect("tree")
    };
    let good = tree(kind::WRAPPER, 0, &["ok"]);
    for name in ["First", "Second"] {
        let checked = program(&format!(
            "type {name} = @ok fn main {{}} r: {name} do return ({name} @ok) endfn"
        ));
        let rendering = Rendering::of_entry(&checked).expect("wrapper");
        let document = rendering.document(&good, &[]).expect("encoded");
        assert_eq!(
            document
                .matches(&format!("path = @app.main.{name} "))
                .count(),
            2
        );
        for bad in [
            tree(kind::WRAPPER, 0, &[]),
            tree(kind::WRAPPER, 0, &["ok", "ok"]),
            tree(kind::WRAPPER, 1, &["ok"]),
            tree(kind::LIST, 0, &["ok"]),
            tree(kind::WRAPPER, 0, &["other"]),
        ] {
            assert!(matches!(
                rendering.value(&bad, &[]),
                Err(RootError::Misfit { .. })
            ));
        }
    }
    // A bare `where` was proved where the value was built, and a `where …
    // else` value exists only where its predicate held: either value is its
    // representation.
    let bare = program("type Good = U8 invariant lambda {n: U8} b: Bool do return (Bool.true) endlambda endtype
        fn main {} r: Good do return (Good 1u8) endfn");
    let one = Tree::new(vec![
        Node::Object {
            kind: kind::WRAPPER,
            variant: 0,
            cells: 1..2,
        },
        Node::Scalar {
            class: class::I32,
            bits: 1,
        },
    ])
    .expect("tree");
    let document = Rendering::of_entry(&bare)
        .expect("a bare invariant is converted")
        .document(&one, &[])
        .expect("encoded");
    assert!(document.contains("path = @app.main.Good "), "{document}");
    let fallible = program("type Good = U8 invariant lambda {n: U8} b: Bool do return (Bool.true) endlambda else 0u8 endinvariant endtype
        fn main {} r: Good do let (Result.ok value = good) = (Good 1u8) return good endfn");
    let document = Rendering::of_entry(&fallible)
        .expect("a fallible invariant is converted")
        .document(&one, &[])
        .expect("encoded");
    assert!(document.contains("path = @app.main.Good "), "{document}");
}

fn check_roots(ids: &[&str]) {
    let corpus = committed_corpus();
    let executables = shared_executables();
    for &id in ids {
        let case = committed(&corpus, id);
        let format = |source: &str| {
            let parsed = vibra_syntax::parse(
                vibra_syntax::DocumentMode::Source,
                None,
                source.as_bytes(),
            );
            vibra_fmt::format_document(&parsed).expect("source formats")
        };
        let once = format(&case.read_file("main.vib").expect("source reads"));
        assert_eq!(format(&once), once);
        program(&once);
        for executor in [Executor::Interpreter, Executor::Stepper] {
            let judged = judge(&case, executor, observe);
            assert!(
                matches!(judged, Judged::Matched),
                "{id}: {executor}: {judged:?}"
            );
        }
        if native_target().is_ok() {
            let judged = judge(&case, Executor::Native, observe_native(executables));
            assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
        }
    }
}

/// A reverse-written record parameter and a nested product `let` with a
/// discard bind the named cells. Each source formats once and rechecks, and
/// each case is judged on every executor.
#[test]
fn destructured_bindings_match_on_both_executors() {
    let corpus = committed_corpus();
    let executables = shared_executables();
    for id in [
        "V2-TYPE-CONTROL-param-record-reverse",
        "V2-TYPE-CONTROL-let-nested-discard",
        "V2-TYPE-CONTROL-let-else-nested",
        "V2-TYPE-CONTROL-param-tuple",
        "V2-TYPE-CONTROL-let-record-pattern",
        "V2-TYPE-CONTROL-let-tuple-pattern",
        "V2-TYPE-CONTROL-match-record-omitted",
        "V2-TYPE-NOMINAL-record-distinct-fields",
    ] {
        let case = committed(&corpus, id);
        let format = |source: &str| {
            let parsed = vibra_syntax::parse(
                vibra_syntax::DocumentMode::Source,
                None,
                source.as_bytes(),
            );
            vibra_fmt::format_document(&parsed).expect("source formats")
        };
        let once = format(&case.read_file("main.vib").expect("source reads"));
        assert_eq!(format(&once), once);
        program(&once);
        for executor in [Executor::Interpreter, Executor::Stepper] {
            let judged = judge(&case, executor, observe);
            assert!(
                matches!(judged, Judged::Matched),
                "{id}: {executor}: {judged:?}"
            );
        }
        if native_target().is_ok() {
            let judged = judge(&case, Executor::Native, observe_native(executables));
            assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
        }
    }
}

/// A `match` takes its first matching arm on the subject as it was, through
/// case, tuple, record and `Bool` patterns; each unselected body recurses
/// without end, so running one cannot match. Each source formats once and
/// rechecks, and each case is judged on every executor.
#[test]
fn selected_arms_match_on_both_executors() {
    let corpus = committed_corpus();
    let executables = shared_executables();
    for id in [
        "V2-TYPE-CONTROL-match-later-arm",
        "V2-TYPE-CONTROL-match-first-arm",
        "V2-TYPE-CONTROL-match-product-arms",
        "V2-TYPE-CONTROL-match-declared-products",
        "V2-TYPE-CONTROL-match-bool-case",
    ] {
        let case = committed(&corpus, id);
        let format = |source: &str| {
            let parsed = vibra_syntax::parse(
                vibra_syntax::DocumentMode::Source,
                None,
                source.as_bytes(),
            );
            vibra_fmt::format_document(&parsed).expect("source formats")
        };
        let once = format(&case.read_file("main.vib").expect("source reads"));
        assert_eq!(format(&once), once);
        program(&once);
        for executor in [Executor::Interpreter, Executor::Stepper] {
            let judged = judge(&case, executor, observe);
            assert!(
                matches!(judged, Judged::Matched),
                "{id}: {executor}: {judged:?}"
            );
        }
        if native_target().is_ok() {
            let judged = judge(&case, Executor::Native, observe_native(executables));
            assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
        }
    }
}

// --- Roots written by hand ---------------------------------------------------

/// Code with no execution IR: one step that leaves the frame of the root with
/// the slot `end` answers.
struct Hand<F: Fn(&mut Context<'_>) -> Result<u32, Halt>> {
    end: F,
}

impl<F: Fn(&mut Context<'_>) -> Result<u32, Halt>> Code for Hand<F> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        match (self.end)(ctx).and_then(|slot| ctx.ret(slot)) {
            Ok(true) => Step::Done,
            Ok(false) => Step::Continue,
            Err(Halt::Trap) => Step::Trap,
            Err(Halt::Exhausted) => Step::Exhausted,
            Err(Halt::Reductions) => Step::Reductions,
            Err(Halt::Failed) => Step::Failed,
        }
    }
}

fn root_of(code: &dyn Code) -> Root<'_> {
    Root {
        code,
        function: 0,
        slots: 4,
        quota: UNBOUNDED,
        globals: 0,
        origins: &[],
        types: vibra_nexus::TypeTable::empty(),
        implementations: vibra_nexus::Implementations::empty(),
    }
}

/// The checked program of `source`, which the check accepts, entered at
/// `main`.
fn program(source: &str) -> CheckedProgram {
    let (check, program) = interpret_program("main.vib", source, "@app.main.main")
        .unwrap_or_else(|error| panic!("{error}"));
    program.unwrap_or_else(|| panic!("the check accepts: {:?}", check.diagnostics()))
}

/// The checked program whose entry returns a value of `ty`.
fn returning(ty: &str) -> CheckedProgram {
    let value = match ty {
        "U8" => "7u8",
        "Void" => "void",
        "Bool" => "(Bool.true)",
        "Bytes" => "(Bytes [255u8])",
        "Str" => "\"warm\"",
        "F32" => "1.5f32",
        "F64" => "1.5f64",
        other => panic!("no value of {other}"),
    };
    program(&format!("fn main {{}} r: {ty} do return {value} endfn\n"))
}

/// What a root written by hand, whose one step is `end`, is observed as at
/// the result type `ty` under `limit` bytes.
fn observed_by_hand(
    ty: &str,
    limit: u64,
    end: impl Fn(&mut Context<'_>) -> Result<u32, Halt>,
) -> Result<Observation, RootError> {
    let program = returning(ty);
    let rendering = Rendering::of_entry(&program).expect("the type is converted");
    let code = Hand { end };
    observe_root(
        &root_of(&code),
        &rendering,
        MemoryBudget::new(limit),
        Vec::new(),
    )
}

const LIMIT: u64 = 1024 * 1024;

/// A value built in a frame that the limit admits, and is itself too large.
fn exhausting(ctx: &mut Context<'_>) -> Result<u32, Halt> {
    ctx.constant_text(1, kind::STR, &"x".repeat(1024))?;
    Ok(1)
}

#[test]
fn a_hand_built_root_is_rendered_at_its_checked_type() {
    type End = fn(&mut Context<'_>) -> Result<u32, Halt>;
    let scalar = |bits: u64| {
        move |ctx: &mut Context<'_>| {
            ctx.scalar(1, class::I32, bits)?;
            Ok(1)
        }
    };
    let text: End = |ctx| {
        ctx.constant_text(1, kind::STR, "warm")?;
        Ok(1)
    };
    let document = |observed: Result<Observation, RootError>| {
        let observation = observed.expect("the root is observed");
        assert_eq!(observation.verdict, Verdict::Accepted);
        assert_eq!(observation.host_event, None);
        observation.document.expect("a result has a document")
    };
    assert_eq!(document(observed_by_hand("U8", LIMIT, scalar(7))), U8_SEVEN);
    assert_eq!(document(observed_by_hand("Void", LIMIT, scalar(0))), VOID);
    assert_eq!(document(observed_by_hand("Str", LIMIT, text)), STR_WARM);
    // The cases of `Bool` are read from its declaration, in declared order.
    let program = returning("Bool");
    let rendering = Rendering::of_entry(&program).expect("`Bool` is converted");
    let mut cases = Vec::new();
    for index in [0, 1] {
        let code = Hand { end: scalar(index) };
        let observed = observe_root(
            &root_of(&code),
            &rendering,
            MemoryBudget::new(LIMIT),
            Vec::new(),
        );
        cases.push(document(observed));
    }
    cases.sort();
    assert_eq!(cases, [bool_document("false"), bool_document("true")]);
}

/// 06 "Floating-point operations": a float is observed from the bits of its
/// cell. "The sign and payload of a NaN MUST NOT be observable": a NaN of
/// either sign and of any payload is the one `@nan`. A finite float is "the
/// shortest decimal digits that round-trip" with its width suffix, "so signed
/// zero is preserved", and an infinity is a `@nonFinite` record.
#[test]
fn a_hand_built_float_is_rendered_from_its_bits_with_one_nan() {
    let document = |ty: &str, class: u8, bits: u64| {
        let end = move |ctx: &mut Context<'_>| {
            ctx.scalar(1, class, bits)?;
            Ok(1)
        };
        let observation =
            observed_by_hand(ty, LIMIT, end).expect("the root is observed");
        assert_eq!(observation.verdict, Verdict::Accepted);
        observation.document.expect("a result has a document")
    };
    let non_finite = |ty: &str, value: &str| {
        format!(
            "{{format = @value.v2 typeInfo = @{ty} value = {{kind = @nonFinite value = @{value}}}}}"
        )
    };
    let finite = |ty: &str, text: &str| {
        format!("{{format = @value.v2 typeInfo = @{ty} value = {text}{ty}}}")
    };
    for bits in [0x7FC0_0000, 0xFFC0_0000, 0x7F80_0001, 0xFFFF_FFFF_u64] {
        assert_eq!(
            document("F32", class::F32, bits),
            non_finite("f32", "nan"),
            "{bits:#x}"
        );
    }
    for bits in [
        0x7FF8_0000_0000_0000,
        0xFFF8_0000_0000_0000,
        0x7FF0_0000_0000_0001,
        u64::MAX,
    ] {
        assert_eq!(
            document("F64", class::F64, bits),
            non_finite("f64", "nan"),
            "{bits:#x}"
        );
    }
    for (ty, class, bits, text) in [
        ("F32", class::F32, 0, "0.0"),
        ("F32", class::F32, 1 << 31, "-0.0"),
        ("F64", class::F64, 0, "0.0"),
        ("F64", class::F64, 1 << 63, "-0.0"),
        ("F32", class::F32, u64::from(1.5_f32.to_bits()), "1.5"),
        ("F64", class::F64, 0.1_f64.to_bits(), "0.1"),
        // One tenth at `F32` is another value than at `F64`, and is written
        // with the digits of its own width.
        ("F32", class::F32, u64::from(0.1_f32.to_bits()), "0.1"),
        (
            "F64",
            class::F64,
            f64::from(0.1_f32).to_bits(),
            "0.10000000149011612",
        ),
    ] {
        let ty_name = ty.to_ascii_lowercase();
        assert_eq!(
            document(ty, class, bits),
            finite(&ty_name, text),
            "{ty} {bits:#x}"
        );
    }
    for (ty, class, bits, value) in [
        ("F32", class::F32, 0x7F80_0000, "positiveInfinity"),
        ("F32", class::F32, 0xFF80_0000, "negativeInfinity"),
        ("F64", class::F64, 0x7FF0_0000_0000_0000, "positiveInfinity"),
        ("F64", class::F64, 0xFFF0_0000_0000_0000, "negativeInfinity"),
    ] {
        let ty_name = ty.to_ascii_lowercase();
        assert_eq!(document(ty, class, bits), non_finite(&ty_name, value));
    }
}

#[test]
fn a_tree_that_does_not_fit_the_checked_type_is_a_named_failure() {
    type End = fn(&mut Context<'_>) -> Result<u32, Halt>;
    let text: End = |ctx| {
        ctx.constant_text(1, kind::STR, "seven")?;
        Ok(1)
    };
    let atom: End = |ctx| {
        ctx.constant_text(1, kind::ATOM, "seven")?;
        Ok(1)
    };
    let wide: End = |ctx| {
        ctx.scalar(1, class::I32, 256)?;
        Ok(1)
    };
    let long: End = |ctx| {
        ctx.scalar(1, class::I64, 7)?;
        Ok(1)
    };
    let one: End = |ctx| {
        ctx.scalar(1, class::I32, 1)?;
        Ok(1)
    };
    let two: End = |ctx| {
        ctx.scalar(1, class::I32, 2)?;
        Ok(1)
    };
    let wrapped: End = |ctx| {
        ctx.scalar(1, class::I32, 7)?;
        ctx.build(2, kind::WRAPPER, 0, &[1])?;
        Ok(2)
    };
    let single: End = |ctx| {
        ctx.scalar(1, class::F32, 0)?;
        Ok(1)
    };
    let double: End = |ctx| {
        ctx.scalar(1, class::F64, 0)?;
        Ok(1)
    };
    for (ty, end, found) in [
        ("U8", text, "text of kind 1 of 5 scalars"),
        ("U8", wide, "a scalar of class 0 with the bits 0x100"),
        ("U8", long, "a scalar of class 1 with the bits 0x7"),
        (
            "U8",
            wrapped,
            "an object of kind 8, variant 0, with 1 cells",
        ),
        ("Void", one, "a scalar of class 0 with the bits 0x1"),
        ("Bool", two, "a scalar of class 0 with the bits 0x2"),
        ("Bool", text, "text of kind 1 of 5 scalars"),
        ("Bytes", text, "text of kind 1 of 5 scalars"),
        ("Str", atom, "text of kind 0 of 5 scalars"),
        ("Str", one, "a scalar of class 0 with the bits 0x1"),
        // A float is the cell of its own width, and no integer.
        ("F32", double, "a scalar of class 3 with the bits 0x0"),
        ("F64", single, "a scalar of class 2 with the bits 0x0"),
        ("F64", long, "a scalar of class 1 with the bits 0x7"),
        ("F32", one, "a scalar of class 0 with the bits 0x1"),
    ] {
        let error = observed_by_hand(ty, LIMIT, end).expect_err("no value of the type");
        let RootError::Misfit {
            expected,
            found: held,
        } = &error
        else {
            panic!("{ty}: {error:?}")
        };
        assert_eq!(held, found, "{ty}");
        assert!(!error.is_unavailable(), "{ty}: a misfit is a failure");
        assert_eq!(
            error.to_string(),
            format!(
                "the result does not fit its checked type: expected a value of \
                 {expected}, and the store holds {found}"
            )
        );
    }
}

#[test]
fn a_type_that_is_not_converted_is_refused_before_a_value_exists() {
    let program = returning("U8");
    // A product that holds a type that is not converted is not converted
    // either, and is named whole.
    let holding = Type::Tuple(vec![Type::U8, Type::Tuple(vec![Type::Never])]);
    for ty in [Type::Never, holding] {
        let error =
            Rendering::at(program.module_set(), &ty).expect_err("not converted");
        assert_eq!(error, RootError::NotObserved(ty.clone()));
        assert!(error.is_unavailable());
        assert_eq!(
            error.to_string(),
            format!("not observed: a result of type {ty}")
        );
    }
}

/// The integrator's ruling for step 03: a failure without a value is a
/// complete frame, so a root that traps is an observation on every executor
/// that has a frame. Its verdict is `unknown`, it has no document and no host
/// event, and its one diagnostic is the trap's, at its origin.
#[test]
fn a_root_that_traps_is_observed_with_its_diagnostic_and_no_value() {
    let origins = [SourceOrigin::new("main.vib", ByteSpan::new(3, 9))];
    for (ordinal, origin) in [(1, Some(&origins[0])), (0, None)] {
        let program = returning("U8");
        let rendering = Rendering::of_entry(&program).expect("the type is converted");
        let code = Hand {
            end: |ctx: &mut Context<'_>| {
                ctx.constant_text(1, kind::STR, "held")?;
                Err(ctx.trap(Trap::InvalidHostValue, ordinal))
            },
        };
        let root = Root {
            origins: &origins,
            ..root_of(&code)
        };
        let frame = stepper_frame(&root, MemoryBudget::new(LIMIT)).expect("a frame");
        assert_eq!(frame.ending, RootEnding::Trap);
        assert_eq!(frame.payload, None);
        assert_eq!(
            frame.diagnostics,
            [FrameDiagnostic::trap(
                Trap::InvalidHostValue,
                origin.cloned()
            )]
        );
        // The frame the harness writes of such a run decodes to this one.
        let line = encode_frame(&frame);
        assert_eq!(decode_frame(line.as_bytes()), Ok(frame.clone()));

        let observation =
            frame_observation(&frame, &rendering, Vec::new()).expect("observed");
        assert_eq!(observation.verdict, Verdict::Unknown);
        assert_eq!(observation.host_event, None);
        assert_eq!(observation.document, None);
        let diagnostics = observation.diagnostics.as_deref().expect("diagnostics");
        let [diagnostic] = diagnostics else {
            panic!("{diagnostics:?}")
        };
        assert_eq!(diagnostic.code().as_atom(), "@runtime.invalidHostValue");
        assert_eq!(diagnostic.source_id(), origin.map(SourceOrigin::source_id));
        assert_eq!(
            diagnostic.primary_span(),
            origin.map_or(ByteSpan::empty_at(0), SourceOrigin::span)
        );
    }
}

/// The integrator's ruling for step 03: the walk has a limit of nodes, a value
/// that several cells hold counts once for each, and a result past the limit
/// is a failure of the harness, which no executor reports as an ending.
#[test]
fn a_result_past_the_limit_of_nodes_is_a_failure_of_the_harness() {
    let doubled = |doublings: u32| {
        move |ctx: &mut Context<'_>| {
            ctx.scalar(1, class::I32, 5)?;
            for _ in 0..doublings {
                ctx.copy(2, 1)?;
                ctx.build(1, kind::TUPLE, 0, &[1, 2])?;
            }
            Ok(1)
        }
    };
    let code = Hand { end: doubled(3) };
    let frame =
        stepper_frame(&root_of(&code), MemoryBudget::new(LIMIT)).expect("a frame");
    assert_eq!(frame.payload.expect("a tree").nodes().len(), 15);

    let error = observed_by_hand("U8", LIMIT, doubled(20)).expect_err("past the limit");
    assert_eq!(error, RootError::Limit);
    assert!(!error.is_unavailable());
    assert_eq!(
        error.to_string(),
        format!("the result has more than {NODE_LIMIT} nodes, which no frame holds")
    );
}

/// A frame that is not one of an expression root is no observation of one.
#[test]
fn a_frame_that_is_not_the_roots_is_a_named_failure() {
    let program = returning("U8");
    let rendering = Rendering::of_entry(&program).expect("the type is converted");
    let code = Hand {
        end: |ctx: &mut Context<'_>| {
            ctx.scalar(1, class::I32, 7)?;
            Ok(1)
        },
    };
    let frame =
        stepper_frame(&root_of(&code), MemoryBudget::new(LIMIT)).expect("a frame");
    assert!(frame_observation(&frame, &rendering, Vec::new()).is_ok());

    let mut dispatched = frame.clone();
    dispatched.dispatches.push(FrameDispatch {
        symbol: "fs.readText".to_owned(),
        invocation: 1,
        room: 0,
    });
    let mut leaked = frame;
    leaked.counters.live = 16;
    for (frame, reason) in [
        (dispatched, "it holds a dispatch of `fs.readText`"),
        (
            leaked,
            "the run left 16 bytes live, and its module values and interned types keep 0",
        ),
    ] {
        let error = frame_observation(&frame, &rendering, Vec::new())
            .expect_err("not the frame of this root");
        assert!(matches!(error, RootError::Frame(_)), "{error:?}");
        assert!(!error.is_unavailable());
        assert!(error.to_string().contains(reason), "{error}");
    }
}
/// Memory exhaustion is the host event, with verdict `unknown`, its
/// diagnostic and no document. It matches a case that expects the event and
/// declares no document, differs at the document from a case that expects a
/// result, and cannot be compared with a case that declares neither.
#[test]
fn a_root_that_exhausts_a_small_limit_is_the_host_event_without_a_document() {
    let exhausted =
        observed_by_hand("U8", 256, exhausting).expect("exhaustion is observed");
    assert_eq!(exhausted.verdict, Verdict::Unknown);
    let event = exhausted.host_event.expect("a host event");
    assert_eq!(event.as_atom(), "@runtime.memoryExhausted");
    assert_eq!(exhausted.document, None);
    let diagnostics = exhausted.diagnostics.as_deref().expect("diagnostics");
    let [diagnostic] = diagnostics else {
        panic!("{diagnostics:?}")
    };
    assert_eq!(diagnostic.code(), event);
    // A limit that does not admit the frame of the root ends the same way.
    let unentered = observed_by_hand("U8", 0, |_| Ok(0)).expect("observed");
    assert_eq!(unentered.host_event, Some(event));
    assert_eq!(unentered.document, None);

    let corpus = committed_corpus();
    let expects_event = committed(&corpus, EXHAUSTED);
    let expects_result = committed(&corpus, LITERAL_SUFFIX);
    let neither = scratch(
        "V2-RUNTIME-root-neither",
        "fn main {} r: U8 do return 7u8 endfn\n",
        "verdict = \"accepted\"\n",
        None,
    );
    let neither = only(&neither);
    let result = ran(&expects_result, Quota::Unbounded);
    for executor in [Executor::Stepper, Executor::Native] {
        let compared = |case: &Case, observation: &Observation| {
            compare_observation(case, executor, Quota::Unbounded, observation)
        };
        assert_eq!(compared(&expects_event, &exhausted), Ok(None), "{executor}");

        let mismatch = compared(&expects_result, &exhausted)
            .expect("the run compares")
            .expect("the run differs");
        assert_eq!(mismatch.difference.path, "result", "{executor}");
        assert_eq!(mismatch.difference.observed, None, "{executor}");

        let reason = compared(neither, &exhausted).expect_err("nothing to compare");
        assert!(
            reason.contains("no `expect.result`"),
            "{executor}: {reason}"
        );

        // Every other absent document stays what it was. A run with a value
        // has nothing to be compared with where the case declares none,
        let reason = compared(&expects_event, &result).expect_err("nothing to compare");
        assert!(
            reason.contains("no `expect.result`"),
            "{executor}: {reason}"
        );
        let reason = compared(neither, &result).expect_err("nothing to compare");
        assert!(
            reason.contains("no `expect.result`"),
            "{executor}: {reason}"
        );
        // and a run without a value that did not end in the event differs.
        let silent = Observation {
            document: None,
            ..result.clone()
        };
        let mismatch = compared(&expects_event, &silent)
            .expect("the run compares")
            .expect("the run differs");
        assert_eq!(mismatch.difference.path, "verdict", "{executor}");
    }
    // The interpreter is held to what a case declares.
    assert_eq!(
        compare_observation(neither, Executor::Interpreter, Quota::Unbounded, &result),
        Ok(None)
    );

    let judged = judge(&expects_event, Executor::Stepper, |_, _, _| {
        Ok(Observed::Observation(Box::new(exhausted.clone())))
    });
    assert!(matches!(judged, Judged::Matched), "{judged:?}");
}

/// The acceptance of step 04: the committed case of memory exhaustion, an
/// `I32` addition over a non-tail recursion, ends in the host event on the
/// stepper and on native code at both quotas: verdict `unknown`, the event, its
/// one diagnostic and no document.
#[test]
fn the_committed_exhaustion_case_is_the_host_event_on_every_path() {
    let corpus = committed_corpus();
    let case = committed(&corpus, EXHAUSTED);
    let exhausted = |observation: &Observation, what: &str| {
        assert_eq!(observation.verdict, Verdict::Unknown, "{what}");
        assert_eq!(
            observation.host_event.map(|code| code.as_atom()),
            Some("@runtime.memoryExhausted"),
            "{what}"
        );
        assert_eq!(observation.document, None, "{what}");
        let diagnostics = observation.diagnostics.as_deref().expect("diagnostics");
        let [diagnostic] = diagnostics else {
            panic!("{what}: {diagnostics:?}")
        };
        assert_eq!(
            diagnostic.code().as_atom(),
            "@runtime.memoryExhausted",
            "{what}"
        );
    };
    for &quota in Quota::ALL {
        exhausted(&ran(&case, quota), &format!("the stepper at {quota}"));
    }
    for executor in [Executor::Interpreter, Executor::Stepper] {
        let judged = judge(&case, executor, observe);
        assert!(matches!(judged, Judged::Matched), "{executor}: {judged:?}");
    }
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "the_committed_exhaustion_case_is_the_host_event_on_every_path",
            reason,
        );
    }
    let executables = shared_executables();
    for &quota in Quota::ALL {
        let observed =
            differential::observe(&case, Executor::Native, quota, executables);
        let Ok(Observed::Observation(observation)) = observed else {
            panic!("native code at {quota}: {observed:?}")
        };
        exhausted(&observation, &format!("native code at {quota}"));
        let mut incomplete = (*observation).clone();
        incomplete.diagnostics = None;
        assert!(
            differential::compare_observation(
                &case,
                Executor::Native,
                quota,
                &incomplete
            )
            .is_err()
        );
        let mut spurious = (*observation).clone();
        spurious.document = Some("0i32".to_owned());
        assert!(!matches!(
            differential::compare_observation(
                &case,
                Executor::Native,
                quota,
                &spurious
            ),
            Ok(None)
        ));
    }
    let judged = judge(&case, Executor::Native, observe_native(executables));
    assert!(matches!(judged, Judged::Matched), "{judged:?}");
}

/// The committed integer cases of step 04, with the document each declares:
/// the three orderings, equality and negation at a signed minimum, and shifts
/// past the width. The documents are written by hand in the cases.
const INTEGER_CASES: [&str; 7] = [
    "V2-RUNTIME-integer-compare-less",
    "V2-RUNTIME-integer-compare-equal",
    "V2-RUNTIME-integer-compare-greater",
    "V2-RUNTIME-integer-equal",
    "V2-RUNTIME-integer-neg-minimum",
    "V2-RUNTIME-integer-shift-zero",
    "V2-RUNTIME-integer-shift-right-negative",
];

/// The successor of `compare_answers_less_equal_and_greater_in_every_executor`:
/// each integer case has its declared document in the interpreter, on the
/// stepper and on native code, at both quotas. An `Ordering` is the case of its
/// declaration, read by index.
#[test]
fn compare_answers_less_equal_and_greater_on_every_executor() {
    let corpus = committed_corpus();
    let cases: Vec<(Case, String)> = INTEGER_CASES
        .iter()
        .map(|id| {
            let case = committed(&corpus, id);
            let document = case.read_file("result.vibon").expect("the document reads");
            (case, document.trim_end().to_owned())
        })
        .collect();
    let variants: BTreeSet<&str> = cases
        .iter()
        .filter_map(|(_, document)| {
            ["less", "equal", "greater"].into_iter().find(|variant| {
                document.ends_with(&format!(" variant = @{variant}}}}}"))
            })
        })
        .collect();
    assert_eq!(variants.len(), 3, "the three orderings are declared");
    check_integer_documents(
        cases,
        "compare_answers_less_equal_and_greater_on_every_executor",
    );
}

#[test]
fn checked_arithmetic_returns_typed_results_on_every_executor() {
    let corpus = committed_corpus();
    let cases = [
        "V2-RUNTIME-checked",
        "V2-RUNTIME-checked-zero-all",
        "V2-RUNTIME-checked-div-zero",
        "V2-RUNTIME-checked-div-min",
        "V2-RUNTIME-checked-rem-min",
        "V2-RUNTIME-checked-rem-negative",
        "V2-RUNTIME-checked-rem-zero",
        "V2-RUNTIME-checked-shift-width",
        "V2-RUNTIME-checked-shift-overflow",
        "V2-RUNTIME-checked-shift-floor",
        "V2-RUNTIME-checked-product",
        "V2-RUNTIME-checked-neg",
    ]
    .into_iter()
    .map(|id| {
        let case = committed(&corpus, id);
        let document = case.read_file("result.vibon").expect("the document reads");
        (case, document.trim_end().to_owned())
    })
    .collect();
    check_integer_documents(
        cases,
        "checked_arithmetic_returns_typed_results_on_every_executor",
    );
}

/// The float rows of 06 "Floating-point operations" on every executor: both
/// widths, the exceptional values, and a list that holds them.
#[test]
fn float_rows_on_every_executor() {
    check_roots(&[
        "V2-RUNTIME-float-nan-observed",
        "V2-RUNTIME-float-nan-negated",
        "V2-RUNTIME-float-ops",
        "V2-RUNTIME-float-zero-order",
        "V2-RUNTIME-float-total-nan",
        "V2-RUNTIME-float-round-width",
        "V2-RUNTIME-float-aggregate",
        "V2-RUNTIME-float-arithmetic",
    ]);
}

/// Dict literals of 06 "Character sequence and dictionary operations" on every
/// executor: keys out of order and repeated, the empty dict, `Dict.entries`,
/// and a user key whose `compare` is its own member. The stepper runs each at
/// both quotas, so a comparison that suspends resumes the same insertion.
#[test]
fn dict_literals_on_every_executor() {
    check_roots(&[
        "V2-RUNTIME-dict-integer-keys",
        "V2-RUNTIME-dict-empty-integer-key",
        "V2-RUNTIME-dict-entries-integer",
        "V2-TYPE-NOMINAL-dict-user-key",
    ]);
}

#[test]
fn integer_conversions_on_every_executor() {
    check_roots(&[
        "V2-TYPE-CONVERT-from-integer",
        "V2-TYPE-CONVERT-tryfrom-integer",
        "V2-TYPE-CONVERT-tryfrom-low",
        "V2-TYPE-CONVERT-tryfrom-high",
        "V2-TYPE-CONVERT-tryfrom-below",
        "V2-TYPE-CONVERT-tryfrom-negative",
    ]);
}

fn check_integer_documents(cases: Vec<(Case, String)>, name: &'static str) {
    for (case, document) in &cases {
        matches_document(case, document);
    }
    if let Err(reason) = native_target() {
        return crate::differential::not_run(name, reason);
    }
    let executables = shared_executables();
    for (case, document) in &cases {
        let id = &case.manifest().id;
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, Executor::Native, quota, executables);
            let Ok(Observed::Observation(observation)) = observed else {
                panic!("{id} at {quota}: {observed:?}")
            };
            assert_eq!(observation.verdict, Verdict::Accepted, "{id} at {quota}");
            assert_eq!(
                observation.document.as_deref(),
                Some(document.as_str()),
                "{id} at {quota}"
            );
        }
        let judged = judge(case, Executor::Native, observe_native(executables));
        assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
    }
}

/// The successor of `the_checker_still_rejects_what_has_no_such_operation`:
/// negation is a member of the signed types only, and both operands of an
/// operation have the one type of its receiver, so the check refuses each
/// program below with the code the specification names.
#[test]
fn the_checker_rejects_what_an_integer_type_has_no_operation_for() {
    let mut programs = Vec::new();
    for unsigned in ["U8", "U16", "U32", "U64"] {
        let literal = format!("1{}", unsigned.to_lowercase());
        programs.push((
            format!("use @std.core.ArithmeticError\nfn f {{}} r: (Result {unsigned} ArithmeticError) do return ({unsigned}.negChecked {literal}) endfn\n"),
            "@name.unknownSymbol",
        ));
        programs.push((
            format!(
                "fn f {{}} r: {unsigned} do return ({unsigned}.neg {literal}) endfn\n"
            ),
            "@name.unknownSymbol",
        ));
    }
    for (receiver, operand) in [("I32", "1u8"), ("U64", "1i64"), ("I8", "1i16")] {
        let literal = format!("1{}", receiver.to_lowercase());
        programs.push((
            format!(
                "fn f {{}} r: {receiver} do return ({receiver}.add {literal} {operand}) endfn\n"
            ),
            "@type.argumentMismatch",
        ));
    }
    programs.push((
        "fn f {} r: U32 do return (U32.shiftLeft 1u32 1u8) endfn\n".to_owned(),
        "@type.argumentMismatch",
    ));
    for (source, code) in programs {
        let (check, program) = interpret_program("main.vib", &source, "@app.main.f")
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(program.is_none(), "{source}");
        let codes: Vec<&str> = check
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code().as_atom())
            .collect();
        assert_eq!(codes, [code], "{source}");
    }
}

/// A source root under a budget its own frame exceeds: the stepper answers
/// the host event at both quotas, and the check's verdict is not reported.
#[test]
fn a_source_root_under_a_budget_too_small_is_the_host_event() {
    let program = returning("Str");
    for quota in [UNBOUNDED, 1] {
        let observation = vibra_conformance::root::run_stepper_root(
            &program,
            quota,
            MemoryBudget::new(0),
            Vec::new(),
        )
        .expect("exhaustion is observed");
        assert_eq!(observation.verdict, Verdict::Unknown);
        assert_eq!(
            observation.host_event.map(|code| code.as_atom().to_owned()),
            Some("@runtime.memoryExhausted".to_owned())
        );
        assert_eq!(observation.document, None);
        let full = vibra_conformance::root::run_stepper_root(
            &program,
            quota,
            INTERPRET_BUDGET,
            Vec::new(),
        )
        .expect("the root runs");
        assert_eq!(full.document.as_deref(), Some(STR_WARM));
    }
}

/// A host that refuses every request.
struct Refusing;

impl Refusing {
    fn fault<T>() -> Result<T, HostFault> {
        Err(HostFault::InvalidHostValue("no host".to_owned()))
    }
}

impl HostContext for Refusing {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        Self::fault()
    }

    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        Self::fault()
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        Self::fault()
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        Self::fault()
    }
}

/// A root shares the origin table of a run: the ordinal of its trap names the
/// origin, and ordinal zero and an ordinal past the table name none.
#[test]
fn the_trap_of_a_root_names_its_origin() {
    let origins = [
        SourceOrigin::new("main.vib", ByteSpan::new(3, 9)),
        SourceOrigin::new("main.vib", ByteSpan::new(12, 20)),
    ];
    for (ordinal, expected) in [
        (0, None),
        (1, Some(origins[0].clone())),
        (2, Some(origins[1].clone())),
        (3, None),
    ] {
        let code = Hand {
            end: |ctx: &mut Context<'_>| {
                Err(ctx.trap(Trap::InvalidCheckedProgram, ordinal))
            },
        };
        let root = Root {
            origins: &origins,
            ..root_of(&code)
        };
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        let Rooted::Trap { trap, origin, .. } = root.enter_in(&mut ctx) else {
            panic!("ordinal {ordinal}: the root traps")
        };
        assert_eq!(trap, Trap::InvalidCheckedProgram);
        assert_eq!(origin, expected, "ordinal {ordinal}");
        assert_eq!(ctx.live_size(), 0);
        assert_eq!(ctx.retained(), Ok(0));
    }
}

// --- The native process -------------------------------------------------------

/// What native code answers for `case`, with executables of its own.
fn observe_native(
    executables: &Executables,
) -> impl FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError> + '_ {
    |case, executor, quota| differential::observe(case, executor, quota, executables)
}

/// The acceptance of step 03: `V2-TYPE-INFER-literal-suffix` and a `Bool`, a
/// `Str` and a `Void` root match on native code at both quotas, with the
/// document the stepper has, from one executable for each case.
#[test]
fn the_scalar_roots_match_on_native_code_at_both_quotas() {
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "the_scalar_roots_match_on_native_code_at_both_quotas",
            reason,
        );
    }
    let committed_corpus = committed_corpus();
    let scratch_cases = [
        (
            "V2-RUNTIME-native-root-bool-true",
            "fn main {} r: Bool do return (Bool.true) endfn\n",
            bool_document("true"),
        ),
        (
            "V2-RUNTIME-native-root-bool-false",
            "fn main {} r: Bool do return (Bool.false) endfn\n",
            bool_document("false"),
        ),
        (
            "V2-RUNTIME-native-root-str",
            "fn main {} r: Str do return \"warm\" endfn\n",
            STR_WARM.to_owned(),
        ),
        (
            "V2-RUNTIME-native-root-void",
            "fn main {} r: Void do return void endfn\n",
            VOID.to_owned(),
        ),
    ]
    .map(|(id, source, document)| (with_result(id, source, &document), document));
    let mut cases = vec![(
        committed(&committed_corpus, LITERAL_SUFFIX),
        U8_SEVEN.to_owned(),
    )];
    cases.extend(
        scratch_cases
            .iter()
            .map(|(corpus, document)| (only(corpus).clone(), document.clone())),
    );

    let directory = scratch_directory("native-roots");
    let executables = Executables::new(directory.clone()).without_cache();
    for (case, document) in &cases {
        let id = &case.manifest().id;
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, Executor::Native, quota, &executables);
            let Ok(Observed::Observation(observation)) = observed else {
                panic!("{id} at {quota}: {observed:?}")
            };
            assert_eq!(observation.verdict, Verdict::Accepted, "{id} at {quota}");
            assert_eq!(observation.host_event, None, "{id} at {quota}");
            assert_eq!(observation.diagnostics.as_deref(), Some(&[][..]), "{id}");
            assert_eq!(
                observation.document.as_deref(),
                Some(document.as_str()),
                "{id}"
            );
            let process = observation.process.as_ref().expect("a process ran");
            assert_eq!(process.status, 0, "{id} at {quota}");
            assert_eq!(process.stderr, "", "{id} at {quota}");
            // The same value on the stepper.
            assert_eq!(ran(case, quota).document, observation.document, "{id}");
        }
        let judged = judge(case, Executor::Native, observe_native(&executables));
        assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
    }
    // One executable for each case, and one process for each quota of each
    // observation: two observed, two judged.
    assert_eq!(executables.builds(), cases.len());
    assert_eq!(executables.runs(), cases.len() * 4);
    drop(executables);
    std::fs::remove_dir_all(&directory).expect("the executables are removed");
}

/// A root native code does not run is unavailable for the reason the stepper
/// gives, and nothing is built for it.
#[test]
fn native_code_refuses_a_root_as_the_stepper_does_and_builds_nothing() {
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "native_code_refuses_a_root_as_the_stepper_does_and_builds_nothing",
            reason,
        );
    }
    let directory = scratch_directory("native-refused");
    let executables = Executables::new(directory.clone()).without_cache();
    let base = scratch_directory("native-refused-corpus");
    let corpus = Corpus::discover(unavailable_root(&base)).expect("the corpus loads");
    let case = only(&corpus);
    let stepper = refused(case);
    for &quota in Quota::ALL {
        let observed =
            differential::observe(case, Executor::Native, quota, &executables);
        let Ok(Observed::Unavailable(reason)) = observed else {
            panic!("{quota}: {observed:?}")
        };
        assert_eq!(reason, stepper, "{quota}");
    }
    assert_eq!((executables.builds(), executables.runs()), (0, 0));
    std::fs::remove_dir_all(&directory).expect("the directory is removed");
}

/// A program that writes `output` and ends with `status`, whatever it is
/// given.
fn stand_in(directory: &std::path::Path, output: &str, status: i32) -> PathBuf {
    std::fs::write(directory.join("output.txt"), output).expect("the output");
    let command = format!("@type \"%~dp0output.txt\"\r\n@exit /b {status}\r\n");
    let shell = format!(
        "printf '%s' {}\nexit {status}\n",
        crate::support::quoted(output)
    );
    crate::support::script(directory, "program", &command, &shell)
}

/// The frame of the literal-suffix root, written by hand in the one layout.
const SEVEN_FRAME: &str = "{format = @rootFrame.v4 root = @expression ending = @returned \
    diagnostics = [] counters = {yields = 0u64 peakFrames = 1u64 tailTransfers = 0u64 \
    peakLive = 64u64 live = 0u64 retained = 0u64} dispatches = [] payload = [{node = @scalar \
    class = 0u8 bits = 7u64}]}";

const COUNTERS: RootCounters = RootCounters {
    yields: 0,
    peak_frames: 1,
    tail_transfers: 0,
    peak_live: 64,
    live: 0,
    retained: 0,
};

/// The frame of a run that ended as `ending` with `diagnostics` and `payload`.
fn frame_of(
    ending: RootEnding,
    diagnostics: Vec<FrameDiagnostic>,
    payload: Option<Tree>,
) -> Frame {
    Frame {
        root: RootKind::Expression,
        ending,
        diagnostics,
        counters: COUNTERS,
        dispatches: Vec::new(),
        payload,
        types: Vec::new(),
        tests: None,
    }
}

/// The acceptance of step 03, with frames no run wrote: a complete frame of a
/// failure matches the case that expects its host event and no result, and
/// every frame that is not exactly one valid frame of this root, with the
/// status of its ending, is a failure of the comparison and never a match.
#[test]
fn an_injected_frame_is_read_under_its_closed_schema() {
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "an_injected_frame_is_read_under_its_closed_schema",
            reason,
        );
    }
    let corpus = committed_corpus();
    let seven_case = committed(&corpus, LITERAL_SUFFIX);
    let exhausted_case = committed(&corpus, EXHAUSTED);
    let seven_program = returning("U8");
    let rendering = Rendering::of_entry(&seven_program).expect("`U8` is converted");
    let directory = scratch_directory("injected-frame");
    let judged = |case: &Case, output: &str, status: i32| {
        let program = stand_in(&directory, output, status);
        judge(case, Executor::Native, |_, _, quota| {
            run_native_root(&program, &rendering, Vec::new(), quota, DEFAULT_DEADLINE)
                .map(|observation| Observed::Observation(Box::new(observation)))
        })
    };

    // The frame written by hand is the one the encoder writes.
    let scalar =
        |bits| Tree::new(vec![Node::Scalar { class: 0, bits }]).expect("a tree");
    let seven = frame_of(RootEnding::Returned, Vec::new(), Some(scalar(7)));
    assert_eq!(encode_frame(&seven), SEVEN_FRAME);
    let matched = judged(&seven_case, &format!("{SEVEN_FRAME}\n"), 0);
    assert!(matches!(matched, Judged::Matched), "{matched:?}");

    // A complete failure frame: the expected host event, and no result.
    let exhausted_frame = encode_frame(&frame_of(
        RootEnding::MemoryExhausted,
        vec![FrameDiagnostic::memory_exhausted()],
        None,
    ));
    assert!(!exhausted_frame.contains("payload"), "{exhausted_frame}");
    let matched = judged(
        &exhausted_case,
        &format!("{exhausted_frame}\n"),
        RuntimeEnding::MemoryExhausted.status(),
    );
    assert!(matches!(matched, Judged::Matched), "{matched:?}");
    // The same frame is no match of a case that expects a result,
    let Judged::Unknown(failure) = judged(
        &seven_case,
        &format!("{exhausted_frame}\n"),
        RuntimeEnding::MemoryExhausted.status(),
    ) else {
        panic!("a failure frame matched a result")
    };
    assert!(failure.reason.contains("result"), "{failure}");
    // and a result is none of the case that expects the event.
    let unexpected = judged(&exhausted_case, &format!("{SEVEN_FRAME}\n"), 0);
    assert!(matches!(unexpected, Judged::Failed(_)), "{unexpected:?}");
    // Another value differs inside the document.
    let eight =
        encode_frame(&frame_of(RootEnding::Returned, Vec::new(), Some(scalar(8))));
    let Judged::Failed(failure) = judged(&seven_case, &format!("{eight}\n"), 0) else {
        panic!("another value matched")
    };
    assert!(failure.reason.contains("value"), "{failure}");
    // A tree that is no value of the checked type is a failure by its name.
    let wide = encode_frame(&frame_of(
        RootEnding::Returned,
        Vec::new(),
        Some(scalar(256)),
    ));
    let Judged::Failed(failure) = judged(&seven_case, &format!("{wide}\n"), 0) else {
        panic!("a misfit matched")
    };
    assert!(
        failure
            .reason
            .contains("the result does not fit its checked type"),
        "{failure}"
    );

    let trap = FrameDiagnostic::trap(Trap::InvalidHostValue, None);
    let with = |edit: &dyn Fn(&mut Frame)| {
        let mut frame = seven.clone();
        edit(&mut frame);
        format!("{}\n", encode_frame(&frame))
    };
    let payload_at = SEVEN_FRAME.find(" payload = ").expect("a payload");
    let cut_payload = SEVEN_FRAME.get(..payload_at + 20).expect("a prefix");
    let target_run = "{format = @targetRun.v2 result = @ok applicationCode = 7u8}";
    let rejected_record = "the standard output is no frame: its record is rejected";
    let rejected_payload = "the standard output is no frame: its payload is rejected";
    let rejected_diagnostics =
        "the standard output is no frame: its diagnostics is rejected";
    let swapped = format!(
        "the status is {}, and that of the frame's ending, `@memoryExhausted`, is {}",
        RuntimeEnding::DefectTrap.status(),
        RuntimeEnding::MemoryExhausted.status()
    );
    let cases: Vec<(&str, String, i32, &str)> = vec![
        (
            "a missing frame",
            String::new(),
            0,
            "the executable wrote no frame",
        ),
        (
            "a second frame",
            format!("{SEVEN_FRAME}\n{SEVEN_FRAME}\n"),
            0,
            "the standard output is not one frame on one line",
        ),
        (
            "a frame with no line end",
            SEVEN_FRAME.to_owned(),
            0,
            "the frame on the standard output has no line end",
        ),
        (
            "a line after the frame with no line end",
            format!("{SEVEN_FRAME}\nx"),
            0,
            "the frame on the standard output has no line end",
        ),
        (
            "another version",
            format!(
                "{}\n",
                SEVEN_FRAME.replace("@rootFrame.v4", "@rootFrame.v3")
            ),
            0,
            rejected_record,
        ),
        (
            "an unknown field",
            format!(
                "{}\n",
                SEVEN_FRAME
                    .replace(" dispatches = []", " dispatches = [] extra = 1u64")
            ),
            0,
            rejected_record,
        ),
        (
            "a field that is absent",
            format!("{}\n", SEVEN_FRAME.replace(" dispatches = []", "")),
            0,
            rejected_record,
        ),
        (
            "another root",
            format!(
                "{}\n",
                SEVEN_FRAME.replace("root = @expression", "root = @tests")
            ),
            0,
            "the standard output is no frame: its root is rejected",
        ),
        (
            "the document of another operation",
            format!("{target_run}\n"),
            7,
            rejected_record,
        ),
        (
            "a missing diagnostic",
            with(&|frame| {
                frame.ending = RootEnding::Trap;
                frame.payload = None;
            }),
            RuntimeEnding::DefectTrap.status(),
            rejected_diagnostics,
        ),
        (
            "a diagnostic beside a result",
            with(&|frame| frame.diagnostics = vec![trap.clone()]),
            0,
            rejected_payload,
        ),
        (
            "a value beside a failed ending",
            with(&|frame| {
                frame.ending = RootEnding::Trap;
                frame.diagnostics = vec![trap.clone()];
            }),
            RuntimeEnding::DefectTrap.status(),
            rejected_payload,
        ),
        (
            "a value beside exhaustion",
            with(&|frame| {
                frame.ending = RootEnding::MemoryExhausted;
                frame.diagnostics = vec![FrameDiagnostic::memory_exhausted()];
            }),
            RuntimeEnding::MemoryExhausted.status(),
            rejected_payload,
        ),
        (
            "a returned ending without a value",
            with(&|frame| frame.payload = None),
            0,
            rejected_payload,
        ),
        (
            "a truncated payload",
            format!("{cut_payload}\n"),
            0,
            rejected_record,
        ),
        (
            "a spelling that is not the canonical one",
            format!(
                "{}\n",
                SEVEN_FRAME.replace("diagnostics = []", "diagnostics =  []")
            ),
            0,
            "the standard output is no frame: its canonical spelling is rejected",
        ),
        (
            "a status that is not the ending's",
            format!("{SEVEN_FRAME}\n"),
            3,
            "the status is 3, and that of the frame's ending, `@returned`, is 0",
        ),
        (
            "the status of another ending",
            format!("{exhausted_frame}\n"),
            RuntimeEnding::DefectTrap.status(),
            &swapped,
        ),
        (
            "a nonempty dispatch list",
            with(&|frame| {
                frame.dispatches.push(FrameDispatch {
                    symbol: "fs.readText".to_owned(),
                    invocation: 1,
                    room: 0,
                });
            }),
            0,
            "it holds a dispatch of `fs.readText`, and an expression root has no host",
        ),
        (
            "yields of a run that is not unbounded",
            with(&|frame| frame.counters.yields = 2),
            0,
            "it did not run at the quota `unbounded` the process was given",
        ),
        (
            "a run that left a value live",
            with(&|frame| frame.counters.live = 16),
            0,
            "the run left 16 bytes live, and its module values and interned types keep 0",
        ),
    ];
    for (what, output, status, reason) in cases {
        let Judged::Failed(failure) = judged(&seven_case, &output, status) else {
            panic!("{what}: no failure for `{output}`")
        };
        assert_eq!(failure.case_id, LITERAL_SUFFIX, "{what}");
        assert_eq!(failure.executor, Executor::Native, "{what}");
        assert_eq!(failure.quota, Quota::Unbounded, "{what}");
        assert!(failure.reason.contains(reason), "{what}: {failure}");
    }
    // A prefix of the frame at every tenth byte, with and without a line end;
    // the codec's own test reads every one.
    for end in (1..SEVEN_FRAME.len()).step_by(10) {
        let prefix = SEVEN_FRAME.get(..end).expect("the frame is ASCII");
        for output in [prefix.to_owned(), format!("{prefix}\n")] {
            let program = stand_in(&directory, &output, 0);
            let error = run_native_root(
                &program,
                &rendering,
                Vec::new(),
                Quota::One,
                DEFAULT_DEADLINE,
            )
            .expect_err("a cut frame is no frame");
            assert!(error.to_string().contains("frame"), "{end}: {error}");
        }
    }
    std::fs::remove_dir_all(&directory).expect("the stand-in is removed");

    // No process at all is a failure too.
    let absent = directory.join("absent.exe");
    let error = run_native_root(
        &absent,
        &rendering,
        Vec::new(),
        Quota::One,
        DEFAULT_DEADLINE,
    )
    .expect_err("no such program");
    assert!(error.to_string().contains("did not run"), "{error}");
}

// --- Products -----------------------------------------------------------------

const STR_TYPE: &str = "{kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []}";

/// `fn main` returning `expression` at the type `result`, after
/// `declarations`.
fn product_source(declarations: &str, result: &str, expression: &str) -> String {
    format!("{declarations}fn main {{}} r: {result} do return {expression} endfn\n")
}

/// The `@value.v2` document of `value`, written by hand, at the checked result
/// type of `source`: the encoder of the interpreter writes it, so the identity
/// of a declared type is the one the type table gives and no executor's.
fn document_at(source: &str, value: Value) -> String {
    let program = program(source);
    let rendering = Rendering::of_entry(&program).expect("the type is converted");
    ObservedValue::new(rendering.value_type().clone(), value)
        .encode(program.module_set().types())
        .expect("the value is one of the type")
        .trim_end()
        .to_owned()
}

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

fn fields(fields: &[(&str, Value)]) -> Value {
    Value::Record(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

/// The product roots: an id, the source, and the value its root returns,
/// written by hand from the source. A declared record is declared against the
/// canonical order of its names and written against its declaration, so each
/// of the three orders is a different one. The `proved` roots build a type
/// with a bare `where`, which leaves no check: the value is its representation.
fn product_roots() -> Vec<(&'static str, String, Value)> {
    let named = "type Named = {name: Str at: {U8 U8}}\n";
    vec![
        (
            "V2-RUNTIME-root-tuple",
            product_source("", "{U8 Str}", "{7u8 \"warm\"}"),
            Value::Tuple(vec![Value::U8(7), text("warm")]),
        ),
        (
            "V2-RUNTIME-root-empty-beside-void",
            product_source("", "{{} Void}", "{{} void}"),
            Value::Tuple(vec![Value::Tuple(Vec::new()), Value::Void]),
        ),
        (
            "V2-RUNTIME-root-record-reversed",
            product_source("", "{a: U8 b: Str}", "{b = \"warm\" a = 7u8}"),
            fields(&[("a", Value::U8(7)), ("b", text("warm"))]),
        ),
        (
            "V2-RUNTIME-root-declared-tuple",
            product_source("type Pair = {U8 Str}\n", "Pair", "(Pair 1u8 \"x\")"),
            Value::Tuple(vec![Value::U8(1), text("x")]),
        ),
        (
            "V2-RUNTIME-root-declared-record",
            product_source(
                "type User = {name: Str id: U8}\n",
                "User",
                "(User id = 1u8 name = \"Ada\")",
            ),
            fields(&[("name", text("Ada")), ("id", Value::U8(1))]),
        ),
        (
            "V2-RUNTIME-root-generic-record",
            product_source(
                "type Box = {item: T} generic {T} endtype\n",
                "(Box U8)",
                "(Box item = 1u8)",
            ),
            fields(&[("item", Value::U8(1))]),
        ),
        (
            "V2-RUNTIME-root-nested-products",
            product_source(
                named,
                "{Named {z: Bool a: {}}}",
                "{(Named at = {3u8 4u8} name = \"n\") {z = (Bool.true) a = {}}}",
            ),
            Value::Tuple(vec![
                fields(&[
                    ("name", text("n")),
                    ("at", Value::Tuple(vec![Value::U8(3), Value::U8(4)])),
                ]),
                fields(&[("a", Value::Tuple(Vec::new())), ("z", Value::bool(true))]),
            ]),
        ),
        (
            "V2-RUNTIME-root-proved-wrapper",
            product_source(
                "type Small = U8 invariant lambda {n: U8} ok: Bool do return (Ordered.less n 9u8) endlambda endtype\n",
                "Small",
                "(Small 2u8)",
            ),
            Value::Wrapper(Box::new(Value::U8(2))),
        ),
        (
            "V2-RUNTIME-root-proved-record",
            product_source(
                "type Range = {high: U8 low: U8} invariant lambda {r: {high: U8 low: U8}} ok: Bool do return (Ordered.lessOrEqual r.low r.high) endlambda endtype\n",
                "Range",
                "(Range low = 1u8 high = 2u8)",
            ),
            fields(&[("high", Value::U8(2)), ("low", Value::U8(1))]),
        ),
        (
            "V2-RUNTIME-root-proved-tuple",
            product_source(
                "type Pair = {U8 Str} invariant lambda {p: {U8 Str}} ok: Bool do return (Bool.true) endlambda endtype\n",
                "Pair",
                "(Pair 1u8 \"x\")",
            ),
            Value::Tuple(vec![Value::U8(1), text("x")]),
        ),
    ]
}

/// Field-read roots: a declared `Str` field, a structural field written
/// against canonical order, a nested read, and a read of a temporary.
fn field_roots() -> Vec<(&'static str, String, Value)> {
    vec![
        (
            "V2-RUNTIME-root-field-str",
            product_source(
                "type User = {name: Str city: Str}\n",
                "Str",
                "(User city = \"York\" name = \"Ada\").name",
            ),
            text("Ada"),
        ),
        (
            "V2-RUNTIME-root-field-structural",
            product_source("", "Str", "{b = \"x\" a = \"y\"}.b"),
            text("x"),
        ),
        (
            "V2-RUNTIME-root-field-nested",
            product_source(
                "type Inner = {city: Str}\ntype Outer = {inner: Inner}\n",
                "Str",
                "(Outer inner = (Inner city = \"York\")).inner.city",
            ),
            text("York"),
        ),
        (
            "V2-RUNTIME-root-field-temporary",
            "type User = {name: Str}\nfn take {s: Str} r: Str do return s endfn\nfn main {} r: Str do return (take (User name = \"held\").name) endfn\n"
                .to_owned(),
            text("held"),
        ),
    ]
}

/// The acceptance of step 13 on the stepper: a `Str` field read matches its
/// document at both quotas, including a nested read and a read of a
/// temporary. The integer cases the guide names stay pending for 04.
#[test]
fn field_roots_match_their_documents_on_the_stepper() {
    let corpus = committed_corpus();
    let ada = "{format = @value.v2 typeInfo = {kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []} value = \"Ada\"}";
    let x = "{format = @value.v2 typeInfo = {kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []} value = \"x\"}";
    matches_document(&committed(&corpus, "V2-TYPE-NOMINAL-field-read-str"), ada);
    matches_document(&committed(&corpus, "V2-TYPE-NOMINAL-field-read"), ada);
    matches_document(
        &committed(&corpus, "V2-TYPE-NOMINAL-structural-record-order"),
        x,
    );
    for (id, source, value) in field_roots() {
        let document = document_at(&source, value);
        let corpus = with_result(id, &source, &document);
        matches_document(only(&corpus), &document);
    }
}

/// The same on native code.
#[test]
fn field_roots_match_on_native_code_at_both_quotas() {
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "field_roots_match_on_native_code_at_both_quotas",
            reason,
        );
    }
    let committed_corpus = committed_corpus();
    let ada = "{format = @value.v2 typeInfo = {kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []} value = \"Ada\"}";
    let x = "{format = @value.v2 typeInfo = {kind = @declared path = @std.str.Str seed = \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments = []} value = \"x\"}";
    let mut cases = vec![
        (
            committed(&committed_corpus, "V2-TYPE-NOMINAL-field-read-str"),
            ada.to_owned(),
        ),
        (
            committed(&committed_corpus, "V2-TYPE-NOMINAL-field-read"),
            ada.to_owned(),
        ),
        (
            committed(&committed_corpus, "V2-TYPE-NOMINAL-structural-record-order"),
            x.to_owned(),
        ),
    ];
    let scratch_cases: Vec<(Corpus, String)> = field_roots()
        .into_iter()
        .map(|(id, source, value)| {
            let document = document_at(&source, value);
            (
                with_result(&id.replace("root", "native-root"), &source, &document),
                document,
            )
        })
        .collect();
    cases.extend(
        scratch_cases
            .iter()
            .map(|(corpus, document)| (only(corpus).clone(), document.clone())),
    );
    let executables = shared_executables();
    for (case, document) in &cases {
        let id = &case.manifest().id;
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, Executor::Native, quota, executables);
            let Ok(Observed::Observation(observation)) = observed else {
                panic!("{id} at {quota}: {observed:?}")
            };
            assert_eq!(observation.verdict, Verdict::Accepted, "{id} at {quota}");
            assert_eq!(observation.host_event, None, "{id} at {quota}");
            assert_eq!(observation.diagnostics.as_deref(), Some(&[][..]), "{id}");
            assert_eq!(
                observation.document.as_deref().map(str::trim_end),
                Some(document.as_str()),
                "{id}"
            );
            let process = observation.process.as_ref().expect("a process ran");
            assert_eq!(process.status, 0, "{id} at {quota}");
            assert_eq!(process.stderr, "", "{id} at {quota}");
        }
        let judged = judge(case, Executor::Native, observe_native(executables));
        assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
    }
}

/// The acceptance of step 09 on the stepper: `V2-TYPE-NOMINAL-empty-tuple` and
/// a root of each product match their documents at both quotas, and the
/// interpreter matches the same documents.
#[test]
fn product_roots_match_their_documents_on_the_stepper() {
    let corpus = committed_corpus();
    let empty = committed(&corpus, EMPTY_TUPLE);
    assert_eq!(
        empty
            .read_file("result.vibon")
            .expect("the document reads")
            .trim_end(),
        EMPTY_TUPLE_DOCUMENT
    );
    matches_document(&empty, EMPTY_TUPLE_DOCUMENT);

    // Two documents written out whole: a structural tuple, and a structural
    // record whose value was written against the canonical order.
    let tuple = format!(
        "{{format = @value.v2 typeInfo = {{kind = @tuple arguments = [@u8 {STR_TYPE}]}} \
         value = {{kind = @tuple values = [7u8 \"warm\"]}}}}"
    );
    let record = format!(
        "{{format = @value.v2 typeInfo = {{kind = @record fields = {{a = @u8 b = {STR_TYPE}}}}} \
         value = {{kind = @record fields = {{a = 7u8 b = \"warm\"}}}}}}"
    );
    for (id, source, value) in product_roots() {
        let document = document_at(&source, value);
        match id {
            "V2-RUNTIME-root-tuple" => assert_eq!(document, tuple),
            "V2-RUNTIME-root-record-reversed" => assert_eq!(document, record),
            _ => {}
        }
        let corpus = with_result(id, &source, &document);
        matches_document(only(&corpus), &document);
    }
}

const EMPTY_TUPLE: &str = "V2-TYPE-NOMINAL-empty-tuple";
const EMPTY_TUPLE_DOCUMENT: &str = "{format = @value.v2 typeInfo = {kind = @tuple arguments = []} value = {kind = @tuple values = []}}";

/// The same on native code: one executable for each case, the document of the
/// stepper at both quotas, status zero and nothing on standard error.
#[test]
fn product_roots_match_on_native_code_at_both_quotas() {
    if let Err(reason) = native_target() {
        return crate::differential::not_run(
            "product_roots_match_on_native_code_at_both_quotas",
            reason,
        );
    }
    let committed_corpus = committed_corpus();
    let scratch_cases: Vec<(Corpus, String)> = product_roots()
        .into_iter()
        .map(|(id, source, value)| {
            let document = document_at(&source, value);
            (
                with_result(&id.replace("root", "native-root"), &source, &document),
                document,
            )
        })
        .collect();
    let mut cases = vec![(
        committed(&committed_corpus, EMPTY_TUPLE),
        EMPTY_TUPLE_DOCUMENT.to_owned(),
    )];
    cases.extend(
        scratch_cases
            .iter()
            .map(|(corpus, document)| (only(corpus).clone(), document.clone())),
    );
    let directory = scratch_directory("native-product-roots");
    let executables = Executables::new(directory.clone()).without_cache();
    for (case, document) in &cases {
        let id = &case.manifest().id;
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, Executor::Native, quota, &executables);
            let Ok(Observed::Observation(observation)) = observed else {
                panic!("{id} at {quota}: {observed:?}")
            };
            assert_eq!(observation.verdict, Verdict::Accepted, "{id} at {quota}");
            assert_eq!(observation.host_event, None, "{id} at {quota}");
            assert_eq!(observation.diagnostics.as_deref(), Some(&[][..]), "{id}");
            assert_eq!(
                observation.document.as_deref().map(str::trim_end),
                Some(document.as_str()),
                "{id}"
            );
            let process = observation.process.as_ref().expect("a process ran");
            assert_eq!(process.status, 0, "{id} at {quota}");
            assert_eq!(process.stderr, "", "{id} at {quota}");
            assert_eq!(ran(case, quota).document, observation.document, "{id}");
        }
        let judged = judge(case, Executor::Native, observe_native(&executables));
        assert!(matches!(judged, Judged::Matched), "{id}: {judged:?}");
    }
    assert_eq!(executables.builds(), cases.len());
    assert_eq!(executables.runs(), cases.len() * 4);
    drop(executables);
    std::fs::remove_dir_all(&directory).expect("the executables are removed");
}

/// What a root written by hand is observed as at the result type of `source`.
fn observed_at(
    source: &str,
    end: impl Fn(&mut Context<'_>) -> Result<u32, Halt>,
) -> Result<Observation, RootError> {
    let program = program(source);
    let rendering = Rendering::of_entry(&program).expect("the type is converted");
    let code = Hand { end };
    observe_root(
        &root_of(&code),
        &rendering,
        MemoryBudget::new(LIMIT),
        Vec::new(),
    )
}

/// The children of a product are walked at their instantiated types: an
/// object of another kind, of another number of cells, of a variant word, and
/// a cell that is no value of its component are each a misfit, named by what
/// the store holds. The empty tuple and `void` are no value of each other's
/// type.
#[test]
fn a_product_of_the_wrong_kind_or_arity_is_a_named_failure() {
    type End = fn(&mut Context<'_>) -> Result<u32, Halt>;
    /// Slot 3 holds an object of `kind` and `variant` over a 7 and "warm".
    fn pair(ctx: &mut Context<'_>, kind: u8, variant: u32) -> Result<u32, Halt> {
        ctx.scalar(1, class::I32, 7)?;
        ctx.constant_text(2, kind::STR, "warm")?;
        ctx.build(3, kind, variant, &[1, 2])?;
        Ok(3)
    }
    let tuple: End = |ctx| pair(ctx, kind::TUPLE, 0);
    let record: End = |ctx| pair(ctx, kind::RECORD, 0);
    let list: End = |ctx| pair(ctx, kind::LIST, 0);
    let tagged: End = |ctx| pair(ctx, kind::TUPLE, 1);
    let swapped: End = |ctx| {
        ctx.constant_text(1, kind::STR, "warm")?;
        ctx.scalar(2, class::I32, 7)?;
        ctx.build(3, kind::TUPLE, 0, &[1, 2])?;
        Ok(3)
    };
    let single: End = |ctx| {
        ctx.scalar(1, class::I32, 7)?;
        ctx.build(3, kind::TUPLE, 0, &[1])?;
        Ok(3)
    };
    let triple: End = |ctx| {
        ctx.scalar(1, class::I32, 7)?;
        ctx.constant_text(2, kind::STR, "warm")?;
        ctx.scalar(0, class::I32, 7)?;
        ctx.build(3, kind::TUPLE, 0, &[1, 2, 0])?;
        Ok(3)
    };
    let empty: End = |ctx| {
        ctx.build(3, kind::TUPLE, 0, &[])?;
        Ok(3)
    };
    let zero: End = |ctx| {
        ctx.scalar(1, class::I32, 0)?;
        Ok(1)
    };
    let a_tuple = product_source("", "{U8 Str}", "{7u8 \"warm\"}");
    let a_record = product_source("", "{a: U8 b: Str}", "{a = 7u8 b = \"warm\"}");
    let a_declared = product_source(
        "type User = {id: U8 name: Str}\n",
        "User",
        "(User id = 7u8 name = \"warm\")",
    );
    let nothing = product_source("", "{}", "{}");
    let void = product_source("", "Void", "void");

    // The controls: each type takes the object of its kind.
    for (source, end) in [
        (&a_tuple, tuple),
        (&a_record, record),
        (&a_declared, record),
        (&nothing, empty),
        (&void, zero),
    ] {
        let observation = observed_at(source, end).expect("the value fits");
        assert!(observation.document.is_some(), "{source}");
    }
    let two = "with 2 cells";
    for (source, end, found) in [
        (
            &a_tuple,
            record,
            format!("an object of kind 6, variant 0, {two}"),
        ),
        (
            &a_tuple,
            list,
            format!("an object of kind 4, variant 0, {two}"),
        ),
        (
            &a_tuple,
            tagged,
            format!("an object of kind 3, variant 1, {two}"),
        ),
        (
            &a_tuple,
            single,
            "an object of kind 3, variant 0, with 1 cells".to_owned(),
        ),
        (
            &a_tuple,
            triple,
            "an object of kind 3, variant 0, with 3 cells".to_owned(),
        ),
        (
            &a_tuple,
            zero,
            "a scalar of class 0 with the bits 0x0".to_owned(),
        ),
        (&a_tuple, swapped, "text of kind 1 of 4 scalars".to_owned()),
        (
            &a_record,
            tuple,
            format!("an object of kind 3, variant 0, {two}"),
        ),
        (
            &a_record,
            swapped,
            "an object of kind 3, variant 0, with 2 cells".to_owned(),
        ),
        (
            &a_declared,
            tuple,
            format!("an object of kind 3, variant 0, {two}"),
        ),
        (
            &a_declared,
            single,
            "an object of kind 3, variant 0, with 1 cells".to_owned(),
        ),
        (
            &nothing,
            zero,
            "a scalar of class 0 with the bits 0x0".to_owned(),
        ),
        (
            &nothing,
            single,
            "an object of kind 3, variant 0, with 1 cells".to_owned(),
        ),
        (
            &void,
            empty,
            "an object of kind 3, variant 0, with 0 cells".to_owned(),
        ),
    ] {
        let error = observed_at(source, end).expect_err("no value of the type");
        let RootError::Misfit { found: held, .. } = &error else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(held, &found, "{source}");
        assert!(!error.is_unavailable(), "{source}: a misfit is a failure");
    }
}

// --- Hand-built programs, linked ----------------------------------------------

/// The program of one function `main` of `slots` slots and `blocks`, which is
/// a root: it takes nothing.
fn hand_program(slots: u32, blocks: Vec<Block>) -> Program {
    Program::new(
        vec![Function::new("main", 0, false, slots, blocks)],
        FuncId(0),
    )
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn scalar_inst(dst: u32, class: ScalarClass, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class,
        bits,
    }
}

fn build_inst(dst: u32, kind: ObjectKind, variant: u32, cells: &[u32]) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind,
        variant,
        cells: cells.iter().copied().map(Slot).collect(),
    }
}

/// Programs written in the execution IR by hand, each with a name: results of
/// every kind of node a program builds, a value two cells share, a branch,
/// and a trap with and without an origin.
fn hand_built() -> Vec<(&'static str, Program)> {
    let returns = |slot| Terminator::Return { value: Slot(slot) };
    let origins = vec![
        SourceOrigin::new("app/main.vib", ByteSpan::new(3, 9)),
        SourceOrigin::new("app/main.vib", ByteSpan::new(20, 34)),
    ];
    let trap = |origin| {
        let term = Terminator::Trap {
            trap: Trap::InvalidHostValue,
            origin: OriginId(origin),
        };
        hand_program(1, vec![block(Vec::new(), term)]).with_origins(origins.clone())
    };
    vec![
        (
            "a scalar",
            hand_program(
                1,
                vec![block(vec![scalar_inst(0, ScalarClass::I32, 7)], returns(0))],
            ),
        ),
        (
            "a wide scalar",
            hand_program(
                1,
                vec![block(
                    vec![scalar_inst(0, ScalarClass::I64, u64::MAX)],
                    returns(0),
                )],
            ),
        ),
        (
            "text",
            hand_program(
                1,
                vec![block(
                    vec![Inst::Constant {
                        dst: Slot(0),
                        constant: ConstId(0),
                    }],
                    returns(0),
                )],
            )
            .with_constants(vec![Constant::Str("warm \u{e9}\n\"".to_owned())]),
        ),
        (
            "bytes and an atom in a record",
            hand_program(
                3,
                vec![block(
                    vec![
                        Inst::Constant {
                            dst: Slot(0),
                            constant: ConstId(0),
                        },
                        Inst::Constant {
                            dst: Slot(1),
                            constant: ConstId(1),
                        },
                        build_inst(2, ObjectKind::Record, 0, &[0, 1]),
                    ],
                    returns(2),
                )],
            )
            .with_constants(vec![
                Constant::Bytes(vec![0, 255, 16]),
                Constant::Atom("app.kind".to_owned()),
            ]),
        ),
        (
            "an enum in a wrapper in a tuple, shared by two cells",
            hand_program(
                4,
                vec![block(
                    vec![
                        scalar_inst(0, ScalarClass::I32, 5),
                        build_inst(1, ObjectKind::Enum, 2, &[0]),
                        build_inst(0, ObjectKind::Wrapper, 0, &[1]),
                        Inst::Copy {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                        build_inst(2, ObjectKind::List, 0, &[]),
                        build_inst(3, ObjectKind::Tuple, 0, &[0, 1, 2]),
                    ],
                    returns(3),
                )],
            ),
        ),
        (
            "the arm a branch selects",
            hand_program(
                2,
                vec![
                    block(
                        vec![scalar_inst(0, ScalarClass::I32, 0)],
                        Terminator::Branch {
                            cond: Slot(0),
                            then_block: BlockId(1),
                            else_block: BlockId(2),
                        },
                    ),
                    block(vec![scalar_inst(1, ScalarClass::I32, 11)], returns(1)),
                    block(
                        vec![scalar_inst(1, ScalarClass::I32, 22)],
                        Terminator::Jump(BlockId(3)),
                    ),
                    block(Vec::new(), returns(1)),
                ],
            ),
        ),
        ("a trap at the second origin", trap(2)),
        ("a trap without an origin", trap(0)),
        (DESCRIPTORS, descriptors_program()),
        (INTERFACES, interfaces_program()),
        (CAPTURE, capture_program(FUNCTION_HEADER)),
        (CAPTURE_PAST, capture_program(FUNCTION_HEADER + 1)),
    ]
}

const CAPTURE: &str = "a capture read after its creator returned";
const CAPTURE_PAST: &str = "a capture slot past the captures";

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Function values, closures
/// and plans": `main` calls a function that builds a function value over one
/// captured scalar and returns it, then calls the value with an argument. The
/// body reads the cell `cell` of its environment and returns it in a tuple
/// with its argument. The value holds one capture, at [`FUNCTION_HEADER`].
fn capture_program(cell: u32) -> Program {
    let returns = |slot| Terminator::Return { value: Slot(slot) };
    let call = |callee, args: &[u32], dst, resume| Terminator::Call {
        callee,
        args: args.iter().copied().map(Slot).collect(),
        dst: Slot(dst),
        resume: BlockId(resume),
    };
    let main = vec![
        block(Vec::new(), call(Callee::Direct(FuncId(1)), &[], 0, 1)),
        block(
            vec![scalar_inst(1, ScalarClass::I32, 4)],
            call(
                Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                &[1],
                2,
                2,
            ),
        ),
        block(vec![Inst::Drop { slot: Slot(0) }], returns(2)),
    ];
    let creator = vec![block(
        vec![
            scalar_inst(0, ScalarClass::I32, 38),
            Inst::Function {
                dst: Slot(1),
                function: FuncId(2),
                captures: vec![Slot(0)],
            },
        ],
        returns(1),
    )];
    // The frame of the body: its parameter, its environment, two temporaries.
    let body = vec![block(
        vec![
            Inst::Cell {
                dst: Slot(2),
                object: Slot(1),
                index: cell,
            },
            build_inst(3, ObjectKind::Tuple, 0, &[2, 0]),
        ],
        returns(3),
    )];
    Program::new(
        vec![
            Function::new("main", 0, false, 3, main),
            Function::new("creator", 0, false, 2, creator),
            Function::new("body", 1, true, 4, body),
        ],
        FuncId(0),
    )
}

const INTERFACES: &str = "one held value at two held types";

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Interface values": a
/// root that returns a tuple of two interface values that hold the same
/// scalar, the first at `I32` and the second at `List(I32)`, over the table
/// of [`descriptors_program`].
fn interfaces_program() -> Program {
    let descriptor = |dst: u32, ty: u32| Inst::Type {
        dst: Slot(dst),
        ty: TypeRef(ty),
    };
    let table = descriptors_program();
    hand_program(
        5,
        vec![block(
            vec![
                scalar_inst(0, ScalarClass::I32, 200),
                descriptor(1, 0),
                build_inst(2, ObjectKind::Interface, 0, &[0, 1]),
                scalar_inst(0, ScalarClass::I32, 200),
                descriptor(1, 1),
                build_inst(3, ObjectKind::Interface, 0, &[0, 1]),
                build_inst(4, ObjectKind::Tuple, 0, &[2, 3]),
            ],
            Terminator::Return { value: Slot(4) },
        )],
    )
    .with_types(table.types, table.type_heads)
}

/// The frame of [`interfaces_program`] returned two interface nodes, each
/// the held scalar and the leaf of its type.
fn assert_two_interfaces(frame: &Frame, what: &str) {
    assert_eq!(frame.ending, RootEnding::Returned, "{what}");
    let tree = frame.payload.as_ref().expect("a returned root has a tree");
    let held = Node::Scalar {
        class: class::I32,
        bits: 200,
    };
    let mut nodes = tree.nodes().to_vec();
    // The two interface nodes, whatever order the walk numbered their cells.
    let cells = |node: &Node| match node {
        Node::Object {
            kind: kind::INTERFACE,
            variant: 0,
            cells,
        } if cells.len() == 2 => cells.clone(),
        other => panic!("{what}: {other:?}"),
    };
    assert_eq!(
        nodes.remove(0),
        Node::Object {
            kind: kind::TUPLE,
            variant: 0,
            cells: 1..3,
        },
        "{what}"
    );
    for (node, index) in [(1, 0), (2, 1)] {
        let cells = cells(tree.node(node).expect("an interface node"));
        assert_eq!(tree.node(cells.start), Some(&held), "{what}");
        assert_eq!(
            tree.node(cells.start + 1),
            Some(&Node::Type { index }),
            "{what}"
        );
    }
    assert_eq!(tree.nodes().len(), 7, "{what}");
    assert_eq!(frame.counters.live, frame.counters.retained, "{what}");
    assert_eq!(
        decode_frame(encode_frame(frame).as_bytes()).as_ref(),
        Ok(frame)
    );
}

const DESCRIPTORS: &str = "the descriptors of three types";

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Test vectors": a root
/// that returns a tuple of the descriptors of `I32`, `List(I32)` and
/// `List(I32)`, over the table of `I32` (0) and `List(I32)` (1).
fn descriptors_program() -> Program {
    let descriptor = |dst: u32, ty: u32| Inst::Type {
        dst: Slot(dst),
        ty: TypeRef(ty),
    };
    hand_program(
        4,
        vec![block(
            vec![
                descriptor(0, 0),
                descriptor(1, 1),
                descriptor(2, 1),
                build_inst(3, ObjectKind::Tuple, 0, &[0, 1, 2]),
            ],
            Terminator::Return { value: Slot(3) },
        )],
    )
    .with_types(
        vec![
            TypeNode {
                form: TypeForm::I32,
                head: 0,
                components: Vec::new(),
            },
            TypeNode {
                form: TypeForm::List,
                head: 0,
                components: vec![TypeRef(0)],
            },
        ],
        Vec::new(),
    )
}

/// The frame of [`descriptors_program`] returned a tuple of three leaves, the
/// last two with one index, and each leaf resolves to its type.
fn assert_three_leaves(frame: &Frame, what: &str) {
    assert_eq!(frame.ending, RootEnding::Returned, "{what}");
    let tree = frame.payload.as_ref().expect("a returned root has a tree");
    assert_eq!(
        tree.nodes(),
        [
            Node::Object {
                kind: kind::TUPLE,
                variant: 0,
                cells: 1..4,
            },
            Node::Type { index: 0 },
            Node::Type { index: 1 },
            Node::Type { index: 1 },
        ],
        "{what}"
    );
    let program = descriptors_program();
    let list = Type::List(Box::new(Type::I32));
    assert_eq!(
        leaves(tree, &program.types, &program.type_heads, &frame.types),
        Ok(vec![(0, Type::I32), (1, list.clone()), (1, list)]),
        "{what}"
    );
    assert_eq!(frame.counters.live, frame.counters.retained, "{what}");
    // The frame the process writes holds the leaves: it reads back as it is.
    assert_eq!(
        decode_frame(encode_frame(frame).as_bytes()).as_ref(),
        Ok(frame)
    );
}

/// Guide 68, the first acceptance line, on the stepper: at both quotas.
#[test]
fn a_root_of_three_descriptors_shows_three_leaves_on_the_stepper() {
    let program = descriptors_program();
    let code = Evaluator::from_verified(verified(&program).expect("it verifies"))
        .unwrap_or_else(|error| panic!("{error:?}"));
    for checkpoints in [UNBOUNDED, 1] {
        let root = code.root(checkpoints).expect("the entry takes nothing");
        let frame = stepper_frame(&root, INTERPRET_BUDGET).expect("a frame");
        assert_three_leaves(&frame, &format!("the stepper at {checkpoints}"));
    }
}

/// Guide 68, the fourth acceptance line: a frame whose leaf names an index
/// the program does not hold fails the harness, and so does a leaf where a
/// checked type expects a value. Neither is an observation, and neither is
/// unavailable.
#[test]
fn a_leaf_of_an_unknown_index_and_a_leaf_at_a_value_fail_the_harness() {
    let program = returning("U8");
    let (lowered, rendering) = lowered_root(&program).expect("the root lowers");
    // No call of this root passes a type argument: its table holds its result
    // type and no other.
    assert_eq!(lowered.types.len(), 1);
    let framed = |nodes: Vec<Node>| {
        let tree = Tree::new(nodes).expect("a tree");
        let frame = frame_of(RootEnding::Returned, Vec::new(), Some(tree));
        // The frame is one a process can write: it is read back first.
        let read = decode_frame(encode_frame(&frame).as_bytes()).expect("a frame");
        frame_observation(&read, &rendering, Vec::new())
    };

    // The control: the value of the type.
    let seven = Node::Scalar {
        class: class::I32,
        bits: 7,
    };
    let observed = framed(vec![seven.clone()]).expect("observed");
    assert_eq!(
        observed.document.as_deref().map(str::trim_end),
        Some(U8_SEVEN)
    );

    // A leaf of an index past the table, as the root and in a cell.
    let pair = |second: Node| {
        vec![
            Node::Object {
                kind: kind::TUPLE,
                variant: 0,
                cells: 1..3,
            },
            seven.clone(),
            second,
        ]
    };
    for nodes in [
        vec![Node::Type { index: 1 }],
        pair(Node::Type { index: 1 }),
        vec![Node::Type { index: u32::MAX }],
    ] {
        let error = framed(nodes).expect_err("no node of the program");
        assert!(matches!(error, RootError::Frame(_)), "{error:?}");
        assert!(!error.is_unavailable());
        assert!(
            error.to_string().contains("and the program holds 1 types"),
            "{error}"
        );
    }

    // A leaf of a node the program holds, where the type expects a value.
    let error = framed(vec![Node::Type { index: 0 }]).expect_err("no value");
    assert_eq!(
        error,
        RootError::Misfit {
            expected: Type::U8,
            found: "the descriptor of the type 0".to_owned(),
        }
    );
    assert!(!error.is_unavailable());

    // The same in a cell of a product.
    let source = product_source("", "{U8 U8}", "{7u8 7u8}");
    let program = self::program(&source);
    let (_, rendering) = lowered_root(&program).expect("the root lowers");
    let tree = Tree::new(pair(seven.clone())).expect("a tree");
    assert!(rendering.value(&tree, &[]).is_ok());
    let tree = Tree::new(pair(Node::Type { index: 0 })).expect("a tree");
    assert_eq!(rendering.leaves(&tree, &[]), Ok(vec![(0, Type::U8)]));
    assert!(
        matches!(
            rendering.value(&tree, &[]),
            Err(RootError::Misfit { ref found, .. }) if found == "the descriptor of the type 0"
        ),
        "{:?}",
        rendering.value(&tree, &[])
    );

    // A conversion over no program holds no type, so any leaf fails it.
    let bare = Rendering::of_entry(&program).expect("the type is converted");
    assert!(matches!(bare.leaves(&tree, &[]), Err(RootError::Frame(_))));
}

/// Guide 68, the third acceptance line: for every `interpret` case the
/// lowering accepts, and for the product roots of this file, the interned
/// result type of the root resolves to the checked result type. With one head
/// row swapped the comparison fails when the result type reaches the row, and
/// it passes again when restored.
#[test]
fn the_interned_result_type_of_every_root_is_its_checked_type() {
    let corpus = committed_corpus();
    let mut sources: Vec<(String, String, String)> = corpus
        .cases()
        .iter()
        .filter(|case| {
            case.manifest().operation
                == vibra_conformance::ConformanceOperation::Interpret
        })
        .filter_map(|case| {
            let source = case.manifest().inputs.source.as_deref()?;
            let entry = case.manifest().inputs.entry.clone()?;
            Some((
                case.manifest().id.clone(),
                case.read_file(source).ok()?,
                entry,
            ))
        })
        .collect();
    let committed = sources.len();
    assert!(committed > 0);
    sources.extend(
        product_roots().into_iter().map(|(id, source, _)| {
            (id.to_owned(), source, "@app.main.main".to_owned())
        }),
    );

    let (mut accepted, mut accepted_committed, mut swapped) = (0, 0, 0);
    let mut unreached = 0;
    for (position, (id, source, entry)) in sources.iter().enumerate() {
        let (_, Some(program)) = interpret_program("main.vib", source, entry)
            .unwrap_or_else(|error| panic!("{id}: {error}"))
        else {
            continue;
        };
        let (mut lowered, index) = match vibra_lower::lower_root(&program) {
            Ok(lowered) => lowered,
            Err(vibra_lower::LowerError::Refused(..)) => continue,
            Err(error) => panic!("{id}: {error}"),
        };
        accepted += 1;
        accepted_committed += usize::from(position < committed);
        let checked =
            result_type(&program).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(verify(&lowered), Ok(()), "{id}");
        assert_eq!(held_to(&lowered, index, checked), Ok(()), "{id}");
        assert_eq!(lowered.resolve_type(index).as_ref(), Ok(checked), "{id}");
        // The result type is interned after each type a descriptor is
        // written from: the table is the one `lower` gives, then what the
        // result type adds to it, which is nothing when a descriptor's type
        // already holds it.
        let plain = vibra_lower::lower(&program)
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(
            lowered.types.get(..plain.types.len()),
            Some(plain.types.as_slice()),
            "{id}"
        );
        assert!(index.index() < lowered.types.len(), "{id}");
        if lowered.types.len() > plain.types.len() {
            assert_eq!(index.index() + 1, lowered.types.len(), "{id}");
        }

        if lowered.type_heads.len() >= 2 {
            lowered.type_heads.swap(0, 1);
            // A table holds rows the result type does not reach: the type a
            // value is widened from under a result of `Any`, the type of a
            // descriptor a function value captures. The swap of two such
            // rows leaves the result type what it was.
            match held_to(&lowered, index, checked) {
                Err(RootError::Defect(_)) => swapped += 1,
                Ok(()) => unreached += 1,
                Err(error) => panic!("{id}: {error:?}"),
            }
            lowered.type_heads.swap(0, 1);
            assert_eq!(held_to(&lowered, index, checked), Ok(()), "{id}");
        }
    }
    assert!(accepted_committed > 0, "no committed case lowers");
    assert!(swapped > 0, "no root has two head rows to swap");
    println!(
        "{accepted} roots lower ({accepted_committed} of {committed} committed interpret \
         cases); {swapped} have two head rows and were swapped, and the result type of \
         {unreached} more reaches neither row"
    );
}

/// The successor of `linked_hand_built_programs_agree_with_the_stepper`:
/// programs written by hand in the execution IR, each stepped as a root and
/// linked against the `harness` archive, say the same in their frames at both
/// quotas: the ending, its diagnostic with its origin, and the tree of the
/// result, node for node. The same under a limit that admits no frame.
#[test]
fn linked_hand_built_roots_agree_with_the_stepper() {
    let target = match native_target() {
        Ok(target) => target,
        Err(reason) => {
            return crate::differential::not_run(
                "linked_hand_built_roots_agree_with_the_stepper",
                reason,
            );
        }
    };
    let toolchain = LinkTools::from_machine().expect("the linker of this machine");
    let archive = archive(ArchiveProfile::Harness).expect("the harness archive");
    let directory = scratch_directory("hand-built-roots");
    let mut endings = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for (index, (name, program)) in hand_built().into_iter().enumerate() {
        let options = BuildOptions {
            triple: target.triple().to_owned(),
            toolchain: toolchain.clone(),
            archive: archive.clone(),
            profile: ArchiveProfile::Harness,
            work_dir: directory.join(format!("{index}-work")),
            output: directory.join(format!("{index}.exe")),
        };
        let built = build_root_program(
            &program,
            &RootRecord {
                root: RootKind::Expression,
                tests: Vec::new(),
            },
            name,
            &options,
        )
        .unwrap_or_else(|error| panic!("{name}: {error}"));
        let code = Evaluator::from_verified(verified(&program).expect("it verifies"))
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        for &quota in Quota::ALL {
            for budget in [INTERPRET_BUDGET, MemoryBudget::new(0)] {
                let checkpoints = match quota {
                    Quota::Unbounded => UNBOUNDED,
                    Quota::One => 1,
                };
                let root = code.root(checkpoints).expect("the entry takes nothing");
                let stepped = stepper_frame(&root, budget)
                    .unwrap_or_else(|error| panic!("{name}: {error}"));
                let (linked, process) = native_root_frame(
                    &built.executable,
                    quota,
                    budget,
                    DEFAULT_DEADLINE,
                )
                .unwrap_or_else(|error| panic!("{name} at {quota}: {error}"));
                let what = format!("{name} at {quota} under {} bytes", budget.bytes);
                assert_eq!(linked.root, stepped.root, "{what}");
                assert_eq!(linked.ending, stepped.ending, "{what}");
                assert_eq!(linked.diagnostics, stepped.diagnostics, "{what}");
                assert_eq!(linked.payload, stepped.payload, "{what}");
                assert_eq!(linked.types, stepped.types, "{what}");
                assert_eq!(linked.dispatches, stepped.dispatches, "{what}");
                for frame in [&linked, &stepped] {
                    assert_eq!(frame.counters.live, frame.counters.retained, "{what}");
                }
                assert_eq!(process.status, linked.ending.status(), "{what}");
                if budget.bytes == 0 {
                    assert_eq!(linked.ending, RootEnding::MemoryExhausted, "{what}");
                }
                // Guide 68, the first acceptance line, in a linked process.
                if name == DESCRIPTORS && budget.bytes != 0 {
                    assert_three_leaves(&linked, &format!("linked = {what}"));
                    assert_three_leaves(&stepped, &format!("stepped = {what}"));
                }
                // Guide 12: the pairing of a held value with its type, and
                // one held value at two types, in a linked process.
                if name == INTERFACES && budget.bytes != 0 {
                    assert_two_interfaces(&linked, &format!("linked = {what}"));
                    assert_two_interfaces(&stepped, &format!("stepped = {what}"));
                }
                // Guide 25: the capture outlives the frame that made the
                // value, and a slot past the captures is a defect of the
                // program in both executors.
                if name == CAPTURE && budget.bytes != 0 {
                    assert_eq!(linked.ending, RootEnding::Returned, "{what}");
                    let scalars: Vec<u64> = linked
                        .payload
                        .iter()
                        .flat_map(Tree::nodes)
                        .filter_map(|node| match node {
                            Node::Scalar { bits, .. } => Some(*bits),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(scalars, [38, 4], "{what}");
                }
                if name == CAPTURE_PAST && budget.bytes != 0 {
                    assert_eq!(linked.ending, RootEnding::Trap, "{what}");
                    assert_eq!(
                        linked.diagnostics,
                        [FrameDiagnostic::trap(Trap::InvalidCheckedProgram, None)],
                        "{what}"
                    );
                }
                endings.insert(linked.ending);
                for node in linked.payload.iter().flat_map(Tree::nodes) {
                    kinds.insert(match node {
                        Node::Scalar { .. } => "scalar",
                        Node::Object { .. } => "object",
                        Node::Text { .. } => "text",
                        Node::Bytes { .. } => "bytes",
                        Node::Opaque { .. } => "opaque",
                        Node::Type { .. } => "type",
                    });
                }
            }
        }
    }
    // Every ending was compared, and every kind of node a program builds.
    assert_eq!(endings.len(), RootEnding::ALL.len());
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["bytes", "object", "scalar", "text", "type"]
    );
    std::fs::remove_dir_all(&directory).expect("the executables are removed");
}

/// 07 "Case operations and inputs": a hand-built `interpret` root that traps
/// is observed as verdict `unknown` with the trap's diagnostic on the
/// stepper and on Windows, at both quotas. A case that expects a result
/// from it differs at the verdict.
#[test]
fn a_hand_built_root_that_traps_is_unknown_on_the_stepper_and_windows() {
    let origins = [SourceOrigin::new("main.vib", ByteSpan::new(3, 9))];
    let program = hand_program(
        1,
        vec![block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidHostValue,
                origin: OriginId(1),
            },
        )],
    )
    .with_origins(origins.to_vec());
    let checked = returning("U8");
    let rendering =
        Rendering::at(checked.module_set(), &Type::U8).expect("U8 is converted");

    let expects_result = with_result(
        "V2-RUNTIME-root-trap-expects-result",
        "fn main {} r: U8 do return 7u8 endfn\n",
        U8_SEVEN,
    );
    let expects_result = only(&expects_result);

    for &quota in Quota::ALL {
        let checkpoints = match quota {
            Quota::Unbounded => UNBOUNDED,
            Quota::One => 1,
        };
        let code = Evaluator::from_verified(verified(&program).expect("it verifies"))
            .unwrap_or_else(|error| panic!("{error:?}"));
        let root = code.root(checkpoints).expect("the entry takes nothing");
        let frame = stepper_frame(&root, INTERPRET_BUDGET).expect("a frame");
        let observation =
            frame_observation(&frame, &rendering, Vec::new()).expect("observed");
        assert_trap_observation(&observation, quota, "stepper");
        let mismatch =
            compare_observation(expects_result, Executor::Stepper, quota, &observation)
                .expect("the run compares")
                .expect("the run differs");
        assert_eq!(mismatch.difference.path, "verdict", "stepper at {quota}");
    }

    let target = match native_target() {
        Ok(target) => target,
        Err(reason) => {
            return crate::differential::not_run(
                "a_hand_built_root_that_traps_is_unknown_on_the_stepper_and_windows",
                reason,
            );
        }
    };
    let toolchain = LinkTools::from_machine().expect("the linker of this machine");
    let archive = archive(ArchiveProfile::Harness).expect("the harness archive");
    let directory = scratch_directory("hand-built-trap-root");
    let options = BuildOptions {
        triple: target.triple().to_owned(),
        toolchain,
        archive,
        profile: ArchiveProfile::Harness,
        work_dir: directory.join("work"),
        output: directory.join("trap.exe"),
    };
    let built = build_root_program(
        &program,
        &RootRecord {
            root: RootKind::Expression,
            tests: Vec::new(),
        },
        "trap",
        &options,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    for &quota in Quota::ALL {
        let observation = run_native_root(
            &built.executable,
            &rendering,
            Vec::new(),
            quota,
            DEFAULT_DEADLINE,
        )
        .unwrap_or_else(|error| panic!("native at {quota}: {error}"));
        assert_trap_observation(&observation, quota, "native");
        let mismatch =
            compare_observation(expects_result, Executor::Native, quota, &observation)
                .expect("the run compares")
                .expect("the run differs");
        assert_eq!(mismatch.difference.path, "verdict", "native at {quota}");
    }
    std::fs::remove_dir_all(&directory).expect("the executable is removed");
}

fn assert_trap_observation(observation: &Observation, quota: Quota, executor: &str) {
    assert_eq!(
        observation.verdict,
        Verdict::Unknown,
        "{executor} at {quota}"
    );
    assert_eq!(observation.host_event, None, "{executor} at {quota}");
    assert_eq!(observation.document, None, "{executor} at {quota}");
    let diagnostics = observation
        .diagnostics
        .as_deref()
        .unwrap_or_else(|| panic!("{executor} at {quota}: diagnostics"));
    let [diagnostic] = diagnostics else {
        panic!("{executor} at {quota}: {diagnostics:?}")
    };
    assert_eq!(
        diagnostic.code().as_atom(),
        "@runtime.invalidHostValue",
        "{executor} at {quota}"
    );
    assert_eq!(
        diagnostic.level(),
        vibra_diagnostics::Level::Error,
        "{executor} at {quota}"
    );
    assert_eq!(
        diagnostic.source_id(),
        Some("main.vib"),
        "{executor} at {quota}"
    );
    assert_eq!(
        diagnostic.primary_span(),
        ByteSpan::new(3, 9),
        "{executor} at {quota}"
    );
}

const ANY_BYTE: &str = "{format = @value.v2 typeInfo = @any value = {kind = @interface held = \
                        {format = @value.v2 typeInfo = @u8 value = 200u8}}}";

/// Guide 12, the first acceptance line: the `U8` 200 widened to `Any`, a list
/// of two interface values with different held types, and a value widened
/// after the call that gives it, each against a document written from the
/// runtime chapter's "Values", on the interpreter, the stepper and Windows at
/// both quotas. Each source formats once and rechecks.
#[test]
fn interface_values_match_on_both_executors() {
    check_roots(&[
        "V2-TYPE-INTERFACE-any-holds-u8",
        "V2-TYPE-INTERFACE-any-list-held-types",
        "V2-TYPE-INTERFACE-any-after-call",
    ]);
}

#[test]
fn hidden_values_fail_observation_on_both_executors() {
    check_roots(&[
        "V2-TOOL-interpret-unshowable",
        "V2-TOOL-interpret-hidden-plan",
        "V2-TOOL-interpret-hidden-functions",
        "V2-TOOL-interpret-unshowable-shown",
    ]);
}

#[test]
fn a_dynamic_held_type_requires_the_observation_diagnostic_alone() {
    let corpus = scratch(
        "V2-RUNTIME-interpret-dynamic-sealed",
        "fn main {} r: Any do return (hide one) endfn\nfn hide {x: T} r: Any generic {T} do return [x] endfn\nfn one {} r: I32 do return 1i32 endfn\n",
        "verdict = \"accepted\"\n[[expect.diagnostics]]\ncode = \"@tool.unsupportedValue\"\nlevel = \"@error\"\nsource = \"main.vib\"\nspan = { start = 0, end = 44 }\n",
        None,
    );
    let case = only(&corpus);
    let mut observed = ran(case, Quota::Unbounded);
    let compare = |observation: &Observation| {
        compare_observation(case, Executor::Stepper, Quota::Unbounded, observation)
    };
    assert_eq!(compare(&observed), Ok(None));
    observed.document = Some(U8_SEVEN.into());
    assert_eq!(
        compare(&observed).unwrap().unwrap().difference.path,
        "result"
    );
    observed.document = None;
    observed.diagnostics = Some(Vec::new());
    assert_eq!(
        compare(&observed).unwrap().unwrap().difference.path,
        "diagnostics.len"
    );
    observed.diagnostics = None;
    assert!(compare(&observed).is_err());
}

#[test]
fn a_visible_callable_refutes_only_the_selected_root_before_execution() {
    let source = include_str!(
        "../../../../conformance/cases/TOOL/V2-TOOL-interpret-record-refused/main.vib"
    );
    let outcome =
        vibra_types::interpret("main.vib", source, "@app.main.main", INTERPRET_BUDGET)
            .unwrap();
    assert!(outcome.root.is_none() && outcome.run.is_none());
    assert!(outcome.check.diagnostics().is_empty());
    assert_eq!(
        outcome.check.interpret_refusal(),
        Some("@command.invalidInput")
    );
    assert!(
        interpret_program("main.vib", source, "@app.main.one")
            .unwrap()
            .1
            .is_some()
    );
}

/// A pure root has no grant source. Use its checked descriptor for an
/// empty list, then supply the sealed leaves a host would have installed.
#[test]
fn a_grant_in_a_held_list_is_sealed_and_siblings_are_still_checked() {
    let program = program(
        "use @std.fs.DirReadText\nfn main {} r: Any do let grants: (List DirReadText) = [] return grants endfn\n",
    );
    let (lowered, rendering) = lowered_root(&program).unwrap();
    let index = lowered
        .types
        .iter()
        .position(|ty| ty.form == TypeForm::List)
        .unwrap();
    let observe = |last| {
        let tree = Tree::new(vec![
            Node::Object {
                kind: kind::INTERFACE,
                variant: 0,
                cells: 1..3,
            },
            Node::Object {
                kind: kind::LIST,
                variant: 0,
                cells: 3..5,
            },
            Node::Type {
                index: u32::try_from(index).unwrap(),
            },
            Node::Opaque { kind: kind::GRANT },
            last,
        ])
        .unwrap();
        let frame = frame_of(RootEnding::Returned, Vec::new(), Some(tree));
        let read = decode_frame(encode_frame(&frame).as_bytes()).unwrap();
        frame_observation(&read, &rendering, Vec::new())
    };
    let observed = observe(Node::Opaque { kind: kind::GRANT }).unwrap();
    assert_eq!(observed.verdict, Verdict::Accepted);
    assert!(observed.document.is_none());
    let diagnostics = observed.diagnostics.unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code().as_atom(), "@tool.unsupportedValue");
    assert!(matches!(
        observe(Node::Opaque { kind: kind::PLAN }),
        Err(RootError::Misfit { .. })
    ));
}

/// The index of the node of `lowered` that is `ty`.
fn node_of(lowered: &Program, ty: &Type) -> u32 {
    (0..u32::try_from(lowered.types.len()).expect("a table"))
        .find(|index| lowered.resolve_type(TypeRef(*index)).as_ref() == Ok(ty))
        .unwrap_or_else(|| panic!("the table holds `{ty}`"))
}

/// An object of `kind` and `variant` over `cells`, none of which is an
/// object.
fn flat(kind: u8, variant: u32, cells: &[Node]) -> Tree {
    let mut nodes = vec![Node::Object {
        kind,
        variant,
        cells: 1..1 + cells.len(),
    }];
    nodes.extend(cells.iter().cloned());
    Tree::new(nodes).expect("a tree")
}

/// Guide 12, the second acceptance line, for the harness: an interface node
/// is two cells, a value and the leaf of its type, and it is converted at the
/// type the leaf names. A frame whose interface node names an index no table
/// holds fails the harness, and so does every node that is no such pairing.
/// None of them is an observation.
#[test]
fn an_interface_node_is_converted_at_the_type_its_leaf_names() {
    let program = self::program("fn main {} r: Any do return 200u8 endfn\n");
    let (lowered, rendering) = lowered_root(&program).expect("the root lowers");
    // The table holds the held type of the widening and the result type.
    assert_eq!(lowered.types.len(), 2);
    let (byte_type, any_type) =
        (node_of(&lowered, &Type::U8), node_of(&lowered, &Type::Any));
    let byte = Node::Scalar {
        class: class::I32,
        bits: 200,
    };
    let leaf = |index: u32| Node::Type { index };
    let framed = |tree: Tree| {
        let frame = frame_of(RootEnding::Returned, Vec::new(), Some(tree));
        // The frame is one a process can write: it is read back first.
        let read = decode_frame(encode_frame(&frame).as_bytes()).expect("a frame");
        frame_observation(&read, &rendering, Vec::new())
    };

    // The control: the runtime chapter's example.
    let good = flat(kind::INTERFACE, 0, &[byte.clone(), leaf(byte_type)]);
    assert_eq!(
        rendering.value(&good, &[]),
        Ok(Value::Interface {
            held_type: Type::U8,
            held: Box::new(Value::U8(200)),
        })
    );
    let observed = framed(good).expect("observed");
    let decoded = vibra_workspace::eval::decode_argument(
        program.module_set(),
        observed.document.as_deref().unwrap(),
        &Type::Any,
        vibra_workspace::eval::EVAL_LIMITS,
    )
    .expect("the held type and value survive the document round trip");
    assert_eq!(
        decoded,
        Value::Interface {
            held_type: Type::U8,
            held: Box::new(Value::U8(200))
        }
    );
    assert_eq!(
        observed.document.as_deref().map(str::trim_end),
        Some(ANY_BYTE)
    );

    // An index no table holds.
    for index in [2, u32::MAX] {
        let forged = flat(kind::INTERFACE, 0, &[byte.clone(), leaf(index)]);
        let error = framed(forged).expect_err("no node of the program");
        assert!(matches!(error, RootError::Frame(_)), "{error:?}");
        assert!(!error.is_unavailable());
        assert!(
            error.to_string().contains("and the program holds 2 types"),
            "{error}"
        );
    }

    // A node that is no pairing of a value with the leaf of its type: one
    // cell, three, the leaf first, a value second, another variant, another
    // kind, and a held value that is no value of the type the leaf names.
    let text = Node::Text {
        kind: kind::STR,
        text: "warm".to_owned(),
    };
    for (what, forged) in [
        (
            "one cell",
            flat(kind::INTERFACE, 0, std::slice::from_ref(&byte)),
        ),
        (
            "the leaf alone",
            flat(kind::INTERFACE, 0, &[leaf(byte_type)]),
        ),
        (
            "three cells",
            flat(
                kind::INTERFACE,
                0,
                &[byte.clone(), leaf(byte_type), leaf(byte_type)],
            ),
        ),
        (
            "the leaf first",
            flat(kind::INTERFACE, 0, &[leaf(byte_type), byte.clone()]),
        ),
        (
            "a scalar second",
            flat(kind::INTERFACE, 0, &[byte.clone(), byte.clone()]),
        ),
        (
            "another variant",
            flat(kind::INTERFACE, 1, &[byte.clone(), leaf(byte_type)]),
        ),
        (
            "a tuple",
            flat(kind::TUPLE, 0, &[byte.clone(), leaf(byte_type)]),
        ),
        (
            "a wrapper",
            flat(kind::WRAPPER, 0, &[byte.clone(), leaf(byte_type)]),
        ),
        (
            "a held value of another type",
            flat(kind::INTERFACE, 0, &[text, leaf(byte_type)]),
        ),
        // The held type is an interface value type, and the held value none.
        (
            "a held type that is `Any`",
            flat(kind::INTERFACE, 0, &[byte.clone(), leaf(any_type)]),
        ),
        (
            "the held value alone",
            Tree::new(vec![byte.clone()]).expect("a tree"),
        ),
    ] {
        let error = framed(forged).expect_err(what);
        assert!(
            matches!(error, RootError::Misfit { .. }),
            "{what}: {error:?}"
        );
        assert!(!error.is_unavailable(), "{what}");
    }

    // A held type the conversion does not read is known only where the value
    // is: the root is unavailable by the name of that type, and no value is
    // guessed.
    let other = hand_program(
        1,
        vec![block(
            vec![scalar_inst(0, ScalarClass::I32, 0)],
            Terminator::Return { value: Slot(0) },
        )],
    )
    .with_types(
        vec![TypeNode {
            form: TypeForm::Never,
            head: 0,
            components: Vec::new(),
        }],
        Vec::new(),
    );
    let over_other = Rendering::of_entry(&program)
        .expect("`Any` is converted")
        .over(&other);
    let held_never = flat(kind::INTERFACE, 0, &[byte, leaf(0)]);
    let error = over_other
        .value(&held_never, &[])
        .expect_err("not converted");
    assert_eq!(error, RootError::NotObserved(Type::Never));
    assert!(error.is_unavailable());
}

/// Guide 12, the third acceptance line. A call whose result is widened is no
/// tail call: the widening is its continuation, so the caller's frame stays
/// while the callee runs. The same chain of calls without the widening
/// replaces each frame.
#[test]
fn a_widening_after_a_call_keeps_the_call_out_of_tail_position() {
    let chain = |result: &str| {
        self::program(&format!(
            "fn main {{}} r: {result} do return (first) endfn\n\
             fn first {{}} r: U8 do return (second) endfn\n\
             fn second {{}} r: U8 do return (third) endfn\n\
             fn third {{}} r: U8 do return 7u8 endfn\n"
        ))
    };
    let counted = |program: &CheckedProgram, checkpoints: u64| {
        let (lowered, _) = lowered_root(program).expect("the root lowers");
        let code = Evaluator::from_verified(verified(&lowered).expect("it verifies"))
            .unwrap_or_else(|error| panic!("{error:?}"));
        let root = code.root(checkpoints).expect("the entry takes nothing");
        let frame = stepper_frame(&root, INTERPRET_BUDGET).expect("a frame");
        assert_eq!(frame.ending, RootEnding::Returned);
        assert_eq!(frame.counters.live, frame.counters.retained);
        (frame.counters.peak_frames, frame.counters.tail_transfers)
    };
    let (plain, widened) = (chain("U8"), chain("Any"));
    for checkpoints in [UNBOUNDED, 1] {
        // Three tail calls in one frame.
        assert_eq!(counted(&plain, checkpoints), (1, 3), "{checkpoints}");
        // The call of `main` returns to the widening: two frames, and the
        // two calls below it are still tail calls.
        assert_eq!(counted(&widened, checkpoints), (2, 2), "{checkpoints}");
    }

    // Each link of this chain widens the result of the next: every call
    // returns to its widening, so the frames grow with the chain.
    let nested = |links: usize| {
        let mut source = String::from(
            "type Box = Any\n\
             fn main {} r: Any do return (link0) endfn\n",
        );
        for link in 0..links {
            source.push_str(&format!(
                "fn link{link} {{}} r: Box do return (Box (link{})) endfn\n",
                link + 1
            ));
        }
        source.push_str(&format!(
            "fn link{links} {{}} r: Box do return (Box 7u8) endfn\n"
        ));
        self::program(&source)
    };
    for links in [1, 4, 16] {
        let expected = u64::try_from(links).expect("a count") + 2;
        assert_eq!(counted(&nested(links), UNBOUNDED), (expected, 0), "{links}");
    }
}

#[test]
fn ingress_reuse_matches_on_both_executors() {
    check_roots(&["V2-CONTRACT-ingress-reuse"]);
}

#[test]
fn left_fold_and_dictionary_conversion_on_every_executor() {
    check_roots(&[
        "V2-TYPE-INTERFACE-iter-fold",
        "V2-TYPE-INTERFACE-iter-fold-empty",
        "V2-TYPE-INTERFACE-iter-fold-order",
        "V2-TYPE-INTERFACE-fold-member-local",
        "V2-TYPE-GENERIC-dict-bounded-key",
        "V2-TYPE-CONVERT-dict-from-list",
        "V2-TYPE-CONVERT-dict-from-list-duplicate",
    ]);
}

#[test]
fn syntax_pass_on_every_executor() {
    let corpus = committed_corpus();
    let executables = shared_executables();
    for id in [
        "V2-SRC-CALLS-indirect-order-temporaries",
        "V2-SRC-EXPR-elseif-order",
        "V2-TYPE-CONTROL-match-anonymous",
        "V2-TYPE-CONTROL-match-guarded",
        "V2-TYPE-CONTROL-match-positional",
        "V2-TYPE-INTERFACE-constant-key",
    ] {
        let case = committed(&corpus, id);
        for executor in [Executor::Interpreter, Executor::Stepper] {
            let result = judge(&case, executor, observe);
            assert!(
                matches!(result, Judged::Matched),
                "{id}: {executor}: {result:?}"
            );
        }
        if let Err(reason) = native_target() {
            crate::differential::not_run("syntax_pass_on_every_executor", reason);
            continue;
        }
        let result = judge(&case, Executor::Native, observe_native(executables));
        assert!(matches!(result, Judged::Matched), "{id}: {result:?}");
    }
}
