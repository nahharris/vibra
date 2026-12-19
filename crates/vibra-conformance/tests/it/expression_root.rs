//! The expression root: an `interpret` case on the stepper, observed as the
//! `@value.v2` document of its result.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation", and `docs/spec/07-diagnostics-and-conformance.md`,
//! "Differential execution". The documents here are written by hand, in the
//! canonical form of the encoder, and never taken from a run.

use std::path::PathBuf;

use vibra_conformance::differential::{
    self, Executables, Executor, Judged, Observation, Observed, Quota,
    compare_observation, judge,
};
use vibra_conformance::root::{Rendering, RootError, observe_root};
use vibra_conformance::{
    Case, Corpus, HandlerError, INTERPRET_BUDGET, Verdict, corpus_root,
};
use vibra_diagnostics::ByteSpan;
use vibra_interp::MemoryBudget;
use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{CheckedProgram, SourceOrigin, Trap, Type, Value};
use vibra_nexus::entry::{Root, Rooted};
use vibra_nexus::{Code, Context, Halt, Step, UNBOUNDED};
use vibra_types::interpret_program;

use crate::support::{rules, scratch_directory, write};

const U8_SEVEN: &str = "{format: @value.v2 typeInfo: @u8 value: 7u8}";
const VOID: &str = "{format: @value.v2 typeInfo: @void value: void}";
const STR_WARM: &str = "{format: @value.v2 typeInfo: {kind: @declared path: @std.str.Str seed: \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments: []} value: \"warm\"}";
const BOOL_TYPE: &str = "{kind: @declared path: @std.bool.Bool seed: \"sha256:4268661a9b49c6b0bb8e217b87210f192a927e613ae076c3286270365f3334c7\" arguments: []}";

/// The document of the `Bool` whose case is `case`.
fn bool_document(case: &str) -> String {
    format!(
        "{{format: @value.v2 typeInfo: {BOOL_TYPE} value: {{kind: @enum typeInfo: \
         {BOOL_TYPE} variant: @{case}}}}}"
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
    let mut none = Executables::new(PathBuf::new());
    differential::observe(case, executor, quota, &mut none)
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
    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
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
            "fn main returns r: Bool do return Bool.true() endfn\n",
            bool_document("true"),
        ),
        (
            "V2-RUNTIME-root-bool-false",
            "fn main returns r: Bool do return Bool.false() endfn\n",
            bool_document("false"),
        ),
        (
            "V2-RUNTIME-root-str",
            "fn main returns r: Str do return \"warm\" endfn\n",
            STR_WARM.to_owned(),
        ),
        (
            "V2-RUNTIME-root-void",
            "fn main returns r: Void do return void endfn\n",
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
        "fn main returns r: Bool do return Bool.false() endfn\n",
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
    let literal = with_result(
        "V2-RUNTIME-root-refused",
        "fn main returns r: I32 do return 7i32 endfn\n",
        "{format: @value.v2 typeInfo: @i32 value: 7i32}",
    );
    let reason = refused(only(&literal));
    assert!(reason.starts_with("not lowered: "), "{reason}");

    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    let option = committed(&corpus, "V2-TYPE-GENERIC-fn-inferred-result");
    assert_eq!(
        refused(&option),
        "not observed: a result of type Option(I32)"
    );
    let tree = committed(&corpus, "V2-TYPE-NOMINAL-recursive-list");
    let reason = refused(&tree);
    assert!(
        reason.starts_with("not observed: a result of type ")
            && reason.ends_with("Tree"),
        "{reason}"
    );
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
    }
}

/// The checked program of `source`, which the check accepts.
fn program(source: &str) -> CheckedProgram {
    let (check, program) = interpret_program("main.vib", source);
    program.unwrap_or_else(|| panic!("the check accepts: {:?}", check.diagnostics()))
}

/// The checked program whose entry returns a value of `ty`.
fn returning(ty: &str) -> CheckedProgram {
    let value = match ty {
        "U8" => "7u8",
        "Void" => "void",
        "Bool" => "Bool.true()",
        "Str" => "\"warm\"",
        other => panic!("no value of {other}"),
    };
    program(&format!(
        "fn main returns r: {ty} do return {value} endfn\n"
    ))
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
        ("Str", atom, "text of kind 0 of 5 scalars"),
        ("Str", one, "a scalar of class 0 with the bits 0x1"),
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
    for ty in [Type::I32, Type::U64, Type::F64] {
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

/// A trap is the error the `interpret` handler gives for an ending it does
/// not observe, and no observation.
#[test]
fn a_root_that_traps_is_an_ending_no_handler_observes() {
    let error = observed_by_hand("U8", LIMIT, |ctx| {
        ctx.constant_text(1, kind::STR, "held")?;
        Err(ctx.trap(Trap::InvalidHostValue, 0))
    })
    .expect_err("a trap is no observation");
    assert!(matches!(error, RootError::Trapped(_)), "{error:?}");
    assert!(!error.is_unavailable());
    assert_eq!(
        error.to_string(),
        "the run ended with @runtime.invalidHostValue, which this handler does not \
         observe yet"
    );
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

    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    let expects_event = committed(&corpus, EXHAUSTED);
    let expects_result = committed(&corpus, LITERAL_SUFFIX);
    let neither = scratch(
        "V2-RUNTIME-root-neither",
        "fn main returns r: U8 do return 7u8 endfn\n",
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

/// The committed case of memory exhaustion is not lowered yet: its answer is
/// the refusal, and never a match by default.
#[test]
fn the_committed_exhaustion_case_is_refused_by_its_form() {
    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    let reason = refused(&committed(&corpus, EXHAUSTED));
    assert!(reason.starts_with("not lowered: "), "{reason}");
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
