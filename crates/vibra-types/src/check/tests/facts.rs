//! The checker's facts (step 12): a fact per node with a status per field,
//! a checked edge per choice with its site and instantiation, and a verdict
//! per body (`docs/spec/05-tooling.md`, "Structural position and semantic
//! envelope"; `docs/spec/07-diagnostics-and-conformance.md`, "Recovery";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q5).

use std::sync::Arc;

use vibra_ir::Type;

use super::super::facts::{
    ApplicationKind, BodyVerdict, CheckedEdge, Dispatch, EdgeKind, Fact, FactStatus,
    Identity, NodeContext, NodeFact, NodeKey, NodeRole, Selection,
};
use super::{SOURCE, at, check_source};
use crate::CheckResult;

/// The facts of the `nth` occurrence of `needle` in `source`, as `result`
/// recorded them.
fn node<'r>(
    result: &'r CheckResult,
    source: &str,
    needle: &str,
    nth: usize,
) -> Result<&'r NodeFact, String> {
    let key = NodeKey::new(&Arc::from(SOURCE), at(source, needle, nth));
    result.facts().node(&key).ok_or_else(|| {
        let known = result
            .facts()
            .nodes()
            .filter(|(key, _)| key.source_id.as_ref() == SOURCE)
            .map(|(key, _)| {
                source
                    .get(key.span.start()..key.span.end())
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect::<Vec<_>>();
        format!("no fact for `{needle}`; facts for {known:#?}")
    })
}

/// The identity of the declaration named `name` whose header `result`
/// recorded in `source`.
fn declared(result: &CheckResult, source: &str, name: &str) -> Result<String, String> {
    let fact = node(result, source, name, 0)?;
    match &fact.identity.value {
        Some(Identity::Declaration(identity)) => Ok(identity.clone()),
        other => Err(format!("`{name}` has the identity {other:?}")),
    }
}

/// `result` with no diagnostic.
fn clean(source: &str) -> Result<CheckResult, String> {
    let result = check_source(SOURCE, source);
    if result.diagnostics().is_empty() {
        Ok(result)
    } else {
        Err(format!("{source}\n{:#?}", result.diagnostics()))
    }
}

/// The edges of `result` whose site is in the module checked, in order.
fn own_edges(result: &CheckResult) -> Vec<&CheckedEdge> {
    result
        .checked_edges()
        .iter()
        .filter(|edge| edge.site.source_id.as_ref() == SOURCE)
        .collect()
}

fn exact<T: Clone>(value: T) -> Fact<T> {
    Fact::exact(value)
}

const DOUBLE: &str =
    "fn double takes {n: I32} returns r: I32 do return (I32.add n n) endfn\n";

/// 05: "A role comes from the grammar or schema slot": a literal argument
/// is `@literal`, its type is observed and expected, the expected type not
/// written, each field `exact`.
#[test]
fn a_literal_argument_has_its_role_and_types() -> Result<(), String> {
    let source =
        format!("{DOUBLE}fn main returns r: I32 do return (double 1i32) endfn\n");
    let result = clean(&source)?;
    let fact = node(&result, &source, "1i32", 0)?;
    assert_eq!(fact.role, exact(NodeRole::Literal));
    assert_eq!(fact.context, exact(NodeContext::Argument));
    assert_eq!(fact.observed, exact(Type::I32));
    assert_eq!(fact.expected, exact((Type::I32, false)));
    assert_eq!(fact.identity.status, FactStatus::Unavailable);
    Ok(())
}

/// 05: "`@std.io` is an atom value in an expression".
#[test]
fn an_atom_in_an_expression_is_an_atom_value() -> Result<(), String> {
    let source = "fn main returns r: Atom do return @std.io endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "@std.io", 0)?;
    assert_eq!(fact.role, exact(NodeRole::AtomValue));
    assert_eq!(fact.observed.status, FactStatus::Exact);
    Ok(())
}

/// 05: "whether the expected type was written": a `let` with a written
/// type expects it of its initializer, written.
#[test]
fn a_written_let_type_is_expected_and_written() -> Result<(), String> {
    let source = "fn main returns r: I32 do let x: I32 be 1i32 endlet return x endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "1i32", 0)?;
    assert_eq!(fact.expected, exact((Type::I32, true)));
    assert_eq!(fact.observed, exact(Type::I32));
    Ok(())
}

/// 05 Application fact: a call of a `fn` is `@function` with the callee's
/// identity, its operands' types, and its result type; it has no dispatch.
#[test]
fn a_direct_call_has_its_application_fact() -> Result<(), String> {
    let source = format!(
        "{DOUBLE}fn main returns r: I32 do let n be 2i32 endlet return (double n) endfn\n"
    );
    let result = clean(&source)?;
    let fact = node(&result, &source, "double(n)", 0)?;
    assert_eq!(fact.role, exact(NodeRole::Application));
    let application = fact
        .application
        .value
        .as_ref()
        .ok_or("no application fact")?;
    assert_eq!(fact.application.status, FactStatus::Exact);
    assert_eq!(application.kind, ApplicationKind::Function);
    assert_eq!(
        application.callee.as_deref(),
        Some(declared(&result, &source, "double")?.as_str())
    );
    assert_eq!(application.positional, [Type::I32]);
    assert_eq!(application.result_type, Some(Type::I32));
    assert_eq!(application.dispatch, exact(None));
    Ok(())
}

/// 05: "Applying a `proc` member builds a plan and performs nothing. An
/// `await` is reported separately": the application is `@procPlan`, and the
/// `await` has the plan's type, which holds its row.
#[test]
fn a_proc_application_is_a_plan_and_its_await_has_the_plan() -> Result<(), String> {
    let source = "proc double takes {n: I32} returns r: I32 do return (I32.add n n) endproc\n\
                  proc main returns r: I32 do return await (double 2i32) endproc\n";
    let result = clean(source)?;
    let plan = node(&result, source, "double(2i32)", 0)?;
    let application = plan
        .application
        .value
        .as_ref()
        .ok_or("no application fact")?;
    assert_eq!(application.kind, ApplicationKind::ProcPlan);
    let awaited = node(&result, source, "await double(2i32)", 0)?;
    assert_eq!(awaited.awaited.status, FactStatus::Exact);
    assert_eq!(awaited.awaited.value, plan.observed.value);
    assert!(
        matches!(awaited.awaited.value, Some(Type::Intent(_))),
        "{awaited:#?}"
    );
    assert_eq!(awaited.observed, exact(Type::I32));
    Ok(())
}

/// 05: "A constructor's `resultType` is `T` for a bare `where` and
/// `Result(T E)` for `where … else`".
#[test]
fn a_construction_has_its_constructor_and_result_type() -> Result<(), String> {
    let source = "type User of {name: Str id: UserId} endtype\n\
                  type UserId of U64 endtype\n\
                  fn main returns r: User do return (User name = \"a\" id = (UserId 1u64)) endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "User(name: \"a\" id: UserId(1u64))", 0)?;
    let application = fact
        .application
        .value
        .as_ref()
        .ok_or("no application fact")?;
    assert_eq!(application.kind, ApplicationKind::Constructor);
    assert_eq!(
        application.callee.as_deref(),
        Some(declared(&result, source, "User")?.as_str())
    );
    let Some(Type::Declared(id, _)) = &application.result_type else {
        return Err(format!("{application:#?}"));
    };
    assert_eq!(id.name(), "User");
    assert_eq!(
        application
            .labels
            .iter()
            .map(|(label, _)| label.as_str())
            .collect::<Vec<_>>(),
        ["name", "id"]
    );
    let source = "type E case bad endtype\ntype Even of I32 where isPositive else (E.bad) endtype\n\
                  fn isPositive takes {raw: I32} returns ok: Bool do \
                  return (Ordered.greater raw 0i32) endfn\n\
                  fn main returns r: (Result Even E) do return (Even 4i32) endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "Even(4i32)", 0)?;
    let application = fact
        .application
        .value
        .as_ref()
        .ok_or("no application fact")?;
    assert_eq!(application.kind, ApplicationKind::Constructor);
    let Some(Type::Declared(result_id, arguments)) = &application.result_type else {
        return Err(format!("{application:#?}"));
    };
    assert_eq!(result_id.name(), "Result");
    assert!(
        matches!(arguments.first(), Some(Type::Declared(even, _)) if even.name() == "Even"),
        "{application:#?}"
    );
    Ok(())
}

/// 05 Application fact, `dispatch`: a call of an implementation's member is
/// `static` and no destination, and its `member` is the member's identity; a `From` conversion, a member with no
/// receiver slot chosen by the expected type, is a destination.
#[test]
fn a_contract_call_has_its_dispatch() -> Result<(), String> {
    let source =
        "fn main returns r: Ordering do return (Ordered.compare 1i32 2i32) endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "Ordered.compare(1i32 2i32)", 0)?;
    let application = fact
        .application
        .value
        .as_ref()
        .ok_or("no application fact")?;
    assert_eq!(application.kind, ApplicationKind::Contract);
    let dispatch = application
        .dispatch
        .value
        .clone()
        .flatten()
        .ok_or(format!("no dispatch: {application:#?}"))?;
    assert_eq!(dispatch.selection, Selection::Static);
    assert!(!dispatch.destination);
    let callee = node(&result, source, "Ordered.compare", 0)?;
    assert_eq!(
        callee.identity.value,
        Some(Identity::Declaration(dispatch.member.clone())),
        "{dispatch:#?}"
    );
    assert_ne!(dispatch.member, "compare");
    assert_eq!(dispatch.receiver, Type::I32);
    let source = "type Celsius of I32\n  impl (From I32)\n    fn convert takes {value: I32} \
                  returns converted: Self do return (Celsius value) endfn\n  endimpl\nendtype\n\
                  fn main returns r: Celsius do return (From.convert 3i32) endfn\n";
    let result = clean(source)?;
    let fact = node(&result, source, "From.convert(3i32)", 0)?;
    let dispatch = fact
        .application
        .value
        .as_ref()
        .and_then(|application| application.dispatch.value.clone().flatten())
        .ok_or(format!("no dispatch: {fact:#?}"))?;
    assert!(dispatch.destination, "{dispatch:#?}");
    assert_eq!(dispatch.selection, Selection::Static);
    assert!(
        dispatch
            .selected
            .as_deref()
            .is_some_and(|selected| selected.ends_with(".convert")),
        "{dispatch:#?}"
    );
    Ok(())
}

/// 05 Application fact, `dispatch.selected` (Q66): a `static` selection of
/// an implementation written in an `impl` block names that block's member,
/// in `@std` as in the local package; a structural selection, whose member
/// is declared nowhere, names none.
#[test]
fn a_static_selection_names_its_member() -> Result<(), String> {
    let dispatch_at = |source: &str, call: &str| -> Result<Dispatch, String> {
        let result = clean(source)?;
        let fact = node(&result, source, call, 0)?;
        fact.application
            .value
            .as_ref()
            .and_then(|application| application.dispatch.value.clone().flatten())
            .ok_or(format!("no dispatch: {fact:#?}"))
    };
    let source =
        "fn main returns r: Ordering do return (Ordered.compare 1i32 2i32) endfn\n";
    let dispatch = dispatch_at(source, "Ordered.compare(1i32 2i32)")?;
    assert_eq!(dispatch.selection, Selection::Static);
    let selected = dispatch.selected.clone().ok_or(format!("{dispatch:#?}"))?;
    assert!(selected.ends_with(".compare"), "{dispatch:#?}");
    assert_ne!(selected, dispatch.member, "{dispatch:#?}");
    let source =
        "fn main returns r: Ordering do return (Ordered.compare @low @low) endfn\n";
    let dispatch = dispatch_at(source, "Ordered.compare(@low @low)")?;
    assert_eq!(dispatch.selection, Selection::Static, "{dispatch:#?}");
    assert_eq!(dispatch.selected, None, "{dispatch:#?}");
    Ok(())
}

/// 05: "Each semantic field is `{status, value}`"; 07 Recovery: "Each fact
/// is `exact`, `recovered`, or `unavailable` on its own": a call that fails
/// to type keeps its exact role, its type is recovered, and nothing decided
/// its application or dispatch.
#[test]
fn a_failed_call_mixes_statuses() -> Result<(), String> {
    let source =
        format!("{DOUBLE}fn main returns r: I32 do return (double \"x\") endfn\n");
    let result = check_source(SOURCE, &source);
    assert!(result.has_errors());
    let fact = node(&result, &source, "double(\"x\")", 0)?;
    assert_eq!(fact.role, exact(NodeRole::Application));
    assert_eq!(fact.context, exact(NodeContext::ReturnOperand));
    assert_eq!(fact.observed.status, FactStatus::Recovered, "{fact:#?}");
    assert_eq!(fact.application.status, FactStatus::Unavailable);
    Ok(())
}

/// 05: the six kinds: a lookup is `@collectionLookup`, a field read
/// `@recordProjection`.
#[test]
fn a_lookup_and_a_projection_have_their_kinds() -> Result<(), String> {
    let source = "type User of {name: Str} endtype\n\
                  fn main takes {xs: (List I32) user: User} returns r: Str do \
                  let first be (xs 0u64) endlet return user.name endfn\n";
    let result = clean(source)?;
    let kind = |needle: &str| -> Result<ApplicationKind, String> {
        node(&result, source, needle, 0)?
            .application
            .value
            .as_ref()
            .map(|application| application.kind)
            .ok_or(format!("no application for `{needle}`"))
    };
    assert_eq!(kind("xs(0u64)")?, ApplicationKind::CollectionLookup);
    assert_eq!(kind("user.name")?, ApplicationKind::RecordProjection);
    Ok(())
}

/// Step 29 report, R5: the callee type is the type of the value applied: a
/// projection's record and a lookup's collection, each the type its operand
/// node observed; every application of a checked body has its result type.
#[test]
fn a_projection_and_a_lookup_apply_their_operand() -> Result<(), String> {
    let source = "type User of {name: Str} endtype\n\
                  fn main takes {xs: (List I32) user: User} returns r: Str do \
                  let first be (xs 0u64) endlet return user.name endfn\n";
    let result = clean(source)?;
    for (application, operand) in [("user.name", "user"), ("xs(0u64)", "xs")] {
        let fact = node(&result, source, application, 0)?;
        let applied = fact
            .application
            .value
            .as_ref()
            .ok_or(format!("no application for `{application}`"))?;
        // The operand's binder, the parameter of that name, has its type.
        let observed = node(&result, source, operand, 0)?.observed.value.clone();
        assert!(observed.is_some(), "`{operand}` has its type");
        assert_eq!(applied.callee_type, observed, "{application}");
        assert_eq!(applied.result_type, fact.observed.value, "{application}");
    }
    Ok(())
}

/// 07 Recovery: "A valid node beside a recovery stays exact": the sound
/// declaration's facts are exact and accepted; the broken body is rejected,
/// its faulty node recovered, and its sound nodes stay exact.
#[test]
fn a_sound_declaration_beside_a_broken_one_stays_exact() -> Result<(), String> {
    let source = format!(
        "{DOUBLE}fn good returns r: I32 do return (double 1i32) endfn\n\
         fn bad returns r: I32 do let y be 5i32 endlet return (double \"x\") endfn\n"
    );
    let result = check_source(SOURCE, &source);
    let good = node(&result, &source, "double(1i32)", 0)?;
    assert_eq!(good.observed, exact(Type::I32));
    assert_eq!(good.application.status, FactStatus::Exact);
    let broken = node(&result, &source, "double(\"x\")", 0)?;
    assert_eq!(broken.observed.status, FactStatus::Recovered);
    let sound = node(&result, &source, "5i32", 0)?;
    assert_eq!(sound.observed, exact(Type::I32));
    assert_eq!(
        result.facts().verdict(&declared(&result, &source, "good")?),
        Some(BodyVerdict::Accepted)
    );
    assert_eq!(
        result.facts().verdict(&declared(&result, &source, "bad")?),
        Some(BodyVerdict::Rejected)
    );
    Ok(())
}

/// 05: "A rejected body never shows exact rows or proofs": a `proc` body
/// with a type error in its last statement is rejected once its end is
/// recorded; the verdict exists only after it, and the other facts of its
/// nodes keep their status.
#[test]
fn a_rejected_body_is_final_after_its_end() -> Result<(), String> {
    let source =
        "proc main returns r: I32 do let a be 1i32 endlet return \"x\" endproc\n";
    let result = check_source(SOURCE, source);
    assert!(result.has_errors());
    let main = declared(&result, source, "main")?;
    assert_eq!(result.facts().verdict(&main), Some(BodyVerdict::Rejected));
    assert_eq!(node(&result, source, "1i32", 0)?.observed, exact(Type::I32));
    let recording = super::super::facts::begin();
    assert_eq!(super::super::facts::Facts::default().verdict(&main), None);
    let resolution = vibra_resolve::resolve(&super::input(&[])?);
    let facts = recording.finish(
        result.diagnostics(),
        result.decided(),
        result.decided(),
        &resolution,
    );
    assert_eq!(facts.verdict(&main), None);
    Ok(())
}

/// Two `Sized` implementations and a `Pair` whose implementation rests on
/// both.
const SIZED: &str = "interface Sized\n  fn size takes {value: Self} returns r: I32 endfn\n\
                     endinterface\n\
                     type Small of I32\n  impl Sized\n    fn size takes {value: Self} \
                     returns r: I32 do return 1i32 endfn\n  endimpl\nendtype\n\
                     type Flag of Bool\n  impl Sized\n    fn size takes {value: Self} \
                     returns r: I32 do return 2i32 endfn\n  endimpl\nendtype\n";

/// A check that records no fact ([`crate::without_facts`], the check behind
/// every command but `query`) still has every checked edge, an output of
/// each check that the source graph's witnesses read, and no node fact.
#[test]
fn a_check_without_facts_keeps_its_checked_edges() -> Result<(), String> {
    let source = format!(
        "{SIZED}fn main returns r: I32 do return (Sized.size (Small 1i32)) endfn\n"
    );
    let recorded = clean(&source)?;
    let bare = crate::without_facts(|| clean(&source))?;
    assert!(!own_edges(&recorded).is_empty());
    assert_eq!(bare.checked_edges(), recorded.checked_edges());
    assert_eq!(bare.facts().nodes().count(), 0);
    assert!(recorded.facts().nodes().count() > 0);
    Ok(())
}

/// 05: "a change to the body of anything a declaration resolves to, however
/// far"; Q5: a call through an interface selects the implementation's
/// member, one `@implementationMember` edge from the caller to it.
#[test]
fn a_selected_member_is_one_edge() -> Result<(), String> {
    let source = format!(
        "{SIZED}fn main returns r: I32 do return (Sized.size (Small 1i32)) endfn\n"
    );
    let result = clean(&source)?;
    let main = declared(&result, &source, "main")?;
    let members = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::ImplementationMember)
        .collect::<Vec<_>>();
    let [edge] = members.as_slice() else {
        return Err(format!("{:#?}", own_edges(&result)));
    };
    assert_eq!(edge.from, main);
    assert_eq!(edge.site.span, at(&source, "Sized.size(Small(1i32))", 0));
    assert!(edge.to.ends_with(".size"), "{edge:#?}");
    assert!(edge.instantiation.contains("Small"), "{edge:#?}");
    Ok(())
}

/// Q5: a default member instantiated for a receiver is one
/// `@defaultMember` edge to the default's declaration.
#[test]
fn a_default_member_is_one_edge() -> Result<(), String> {
    let source = "fn main returns r: Bool do return (Ordered.less 1i32 2i32) endfn\n";
    let result = clean(source)?;
    let defaults = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::DefaultMember)
        .collect::<Vec<_>>();
    let [edge] = defaults.as_slice() else {
        return Err(format!("{:#?}", own_edges(&result)));
    };
    assert_eq!(edge.instantiation, "[@i32]");
    assert_eq!(edge.from, declared(&result, source, "main")?);
    Ok(())
}

/// Q5: a bound of a generic callee is satisfied at its application by one
/// `@conformance` edge from the caller to the implementation.
#[test]
fn a_bound_rests_on_a_conformance_edge() -> Result<(), String> {
    let source = format!(
        "{SIZED}fn show(T) takes {{x: T}} returns r: I32 given {{T: Sized}} do \
         return (Sized.size x) endfn\n\
         fn main returns r: I32 do return (show (Small 1i32)) endfn\n"
    );
    let result = clean(&source)?;
    let main = declared(&result, &source, "main")?;
    let conformances = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::Conformance && edge.from == main)
        .collect::<Vec<_>>();
    let [edge] = conformances.as_slice() else {
        return Err(format!("{:#?}", own_edges(&result)));
    };
    assert_eq!(edge.site.span, at(&source, "show(Small(1i32))", 0));
    assert!(edge.instantiation.contains("Small"), "{edge:#?}");
    Ok(())
}

/// Q5 with 05 Edits and identity: an `impl` block's identity is its name,
/// so one `impl Feed(U8)` whose target is written plain, with a comment
/// inside, or with odd layout gives one identity to the conformance a bound
/// rests on and to the member a call selects.
#[test]
fn a_choice_identity_does_not_follow_the_targets_layout() -> Result<(), String> {
    let edges = |target: &str| -> Result<(String, String), String> {
        let source = format!(
            "interface Feed(S)\n  fn feed takes {{x: Self item: S}} returns r: U8 endfn\n\
             endinterface\n\
             type Box of U8\n  impl {target}\n    fn feed takes {{x: Self item: U8}} \
             returns r: U8 do return 1u8 endfn\n  endimpl\nendtype\n\
             fn eat(T) takes {{x: T}} returns r: U8 given {{T: Feed(U8)}} do \
             return (Feed.feed x 1u8) endfn\n\
             fn main returns r: U8 do let a be (eat (Box 0u8)) endlet \
             return (Feed.feed (Box 0u8) 2u8) endfn\n"
        );
        let result = clean(&source)?;
        let to = |kind: EdgeKind| {
            own_edges(&result)
                .into_iter()
                .find(|edge| edge.kind == kind)
                .map(|edge| edge.to.clone())
                .ok_or(format!("no {kind:?} edge: {:#?}", own_edges(&result)))
        };
        Ok((
            to(EdgeKind::Conformance)?,
            to(EdgeKind::ImplementationMember)?,
        ))
    };
    let plain = edges("Feed(U8)")?;
    let block = vibra_resolve::implementation_identity(
        super::super::SOURCE_PACKAGE,
        super::super::SOURCE_VERSION,
        super::super::SOURCE_MODULE,
        "Box",
        "Feed(U8)",
    );
    assert_eq!(plain.0, block.as_str());
    assert_eq!(plain.1, format!("{}.feed", block.as_str()));
    assert_eq!(edges("Feed(U8 // the item\n  )")?, plain);
    assert_eq!(edges("Feed(\n      U8   )")?, plain);
    Ok(())
}

/// Q5: "two sites that select one declaration at different instantiations
/// are two edges", and two at one instantiation differ by their site;
/// exchanging the sites in the source exchanges the edges.
#[test]
fn each_site_is_its_own_edge() -> Result<(), String> {
    let calls = |first: &str, second: &str| {
        format!(
            "fn main returns r: Bool do \
             let a be (Ordered.less {first}) endlet let b be (Ordered.less {second}) endlet \
             let c be (Ordered.less 3i32 4i32) endlet let d be (Ordered.less 3i64 4i64) endlet \
             return a endfn\n"
        )
    };
    let source = calls("1i32 2i32", "1i64 2i64");
    let result = clean(&source)?;
    let defaults = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::DefaultMember)
        .collect::<Vec<_>>();
    let [a, b, c, d] = defaults.as_slice() else {
        return Err(format!("{defaults:#?}"));
    };
    assert!(
        [b, c, d]
            .iter()
            .all(|edge| edge.to == a.to && edge.from == a.from)
    );
    assert_eq!(a.instantiation, c.instantiation);
    assert_ne!(a.site, c.site);
    assert_eq!(b.instantiation, d.instantiation);
    assert_ne!(b.site, d.site);
    assert_ne!(a.instantiation, b.instantiation);
    assert_eq!(a.site.span, at(&source, "Ordered.less(1i32 2i32)", 0));
    let exchanged = calls("1i64 2i64", "1i32 2i32");
    let result = clean(&exchanged)?;
    let defaults = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::DefaultMember)
        .collect::<Vec<_>>();
    let [first, second, ..] = defaults.as_slice() else {
        return Err(format!("{defaults:#?}"));
    };
    assert_eq!(first.instantiation, b.instantiation);
    assert_eq!(second.instantiation, a.instantiation);
    assert_eq!(
        first.site.span,
        at(&exchanged, "Ordered.less(1i64 2i64)", 0)
    );
    Ok(())
}

/// Q5 and the full instantiation of "The seams of step 02": a member type
/// parameter is part of the instantiation whatever the callable type shows,
/// so two selections that differ only there are two instantiations.
#[test]
fn a_member_type_argument_distinguishes_two_choices() -> Result<(), String> {
    let source = "interface Picker\n  fn pick(U) takes {x: Self} labelled {spare: (List U) be []} \
                  returns y: Self do return x endfn\nendinterface\n\
                  type Box of I32\n  impl Picker endimpl\nendtype\n\
                  fn main returns r: Box do \
                  let a be (Picker.pick (Box 1i32) spare = [1i32]) endlet \
                  return (Picker.pick a spare = [\"s\"]) endfn\n";
    let result = clean(source)?;
    let defaults = own_edges(&result)
        .into_iter()
        .filter(|edge| edge.kind == EdgeKind::DefaultMember)
        .collect::<Vec<_>>();
    let [first, second] = defaults.as_slice() else {
        return Err(format!("{:#?}", own_edges(&result)));
    };
    assert_eq!(first.to, second.to);
    assert_ne!(first.instantiation, second.instantiation);
    assert!(first.instantiation.ends_with("@i32]"), "{first:#?}");
    assert!(second.instantiation.contains("Str"), "{second:#?}");
    Ok(())
}

/// Q5, the goal loop of `evidence`: a bound resting on an implementation
/// whose own bounds rest on two more gives three `@conformance` edges at
/// the one application; without the second bound, two.
#[test]
fn each_conformance_a_bound_rests_on_is_an_edge() -> Result<(), String> {
    let program = |bounds: &str| {
        format!(
            "{SIZED}type Pair(A B) of {{a: A b: B}} given {{{bounds}}}\n  impl Sized\n    \
             fn size takes {{value: Self}} returns r: I32 do return 3i32 endfn\n  endimpl\n\
             endtype\n\
             fn show(T) takes {{x: T}} returns r: I32 given {{T: Sized}} do \
             return (Sized.size x) endfn\n\
             fn main returns r: I32 do return (show (Pair a = (Small 4i32) b = (Flag true))) endfn\n"
        )
    };
    let count = |source: &str| -> Result<Vec<CheckedEdge>, String> {
        let result = clean(source)?;
        let main = declared(&result, source, "main")?;
        let site = at(source, "show(Pair(a: Small(4i32) b: Flag(true)))", 0);
        Ok(own_edges(&result)
            .into_iter()
            .filter(|edge| {
                edge.kind == EdgeKind::Conformance
                    && edge.from == main
                    && edge.site.span == site
            })
            .cloned()
            .collect())
    };
    let both = count(&program("A: Sized B: Sized"))?;
    assert_eq!(both.len(), 3, "{both:#?}");
    let mut targets = both.iter().map(|edge| edge.to.clone()).collect::<Vec<_>>();
    targets.sort();
    targets.dedup();
    assert_eq!(targets.len(), 3);
    let one = count(&program("A: Sized"))?;
    assert_eq!(one.len(), 2, "{one:#?}");
    Ok(())
}

/// Q5: a direct call is a source reference, no checked edge.
#[test]
fn a_direct_call_has_no_edge() -> Result<(), String> {
    let source =
        format!("{DOUBLE}fn main returns r: I32 do return (double 2i32) endfn\n");
    let result = clean(&source)?;
    let main = declared(&result, &source, "main")?;
    assert!(
        own_edges(&result).iter().all(|edge| edge.from != main),
        "{:#?}",
        own_edges(&result)
    );
    Ok(())
}

/// Q5: an edge is exported only after the selection is final, so a call
/// with no implementation for its receiver has none.
#[test]
fn a_failed_selection_has_no_edge() -> Result<(), String> {
    let source = format!(
        "{SIZED}type Other of I32 endtype\n\
         fn show(T) takes {{x: T}} returns r: I32 given {{T: Sized}} do \
         return (Sized.size x) endfn\n\
         fn main returns r: I32 do return (show (Other 1i32)) endfn\n"
    );
    let result = check_source(SOURCE, &source);
    assert!(
        result
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code()
                == vibra_diagnostics::DiagnosticCode::TypeUnsatisfiedBound),
        "{:#?}",
        result.diagnostics()
    );
    let site = at(&source, "show(Other(1i32))", 0);
    assert!(
        own_edges(&result).iter().all(|edge| edge.site.span != site),
        "{:#?}",
        own_edges(&result)
    );
    Ok(())
}

/// 05: the context list: each expression's context is the innermost slot
/// that holds it, whatever the checker found of it.
#[test]
fn each_slot_gives_its_context() -> Result<(), String> {
    let source = "type E case bad endtype\n\
                  let limit: I32 be 3i32 endlet\n\
                  fn pick takes {x: I32} labelled {y: I32 be 4i32} returns r: I32 do \
                  let a be 5i32 endlet \
                  let [b] be [x] else return 6i32 endlet \
                  let g be lambda takes {z: I32} returns s: I32 do return z endlambda endlet \
                  if (Ordered.greater a b) then return 7i32 else return (g y) endif endfn\n\
                  fn safe takes {x: I32} returns r: (Result I32 E) \
                  requires (Ordered.greater x 1i32) else (Result.err error = (E.bad)) do \
                  return (Result.ok value = x) endfn\n\
                  proc main returns r: I32 do return (pick 8i32) endproc\n";
    let result = check_source(SOURCE, source);
    let context = |needle: &str, nth: usize| -> Result<NodeContext, String> {
        let fact = node(&result, source, needle, nth)?;
        assert_eq!(
            fact.context.status,
            FactStatus::Exact,
            "{needle}: {fact:#?}"
        );
        fact.context
            .value
            .ok_or(format!("no context for `{needle}`"))
    };
    assert_eq!(context("pick", 0)?, NodeContext::Module);
    assert_eq!(context("3i32", 0)?, NodeContext::Initializer);
    assert_eq!(context("4i32", 0)?, NodeContext::Parameter);
    assert_eq!(context("5i32", 0)?, NodeContext::LetValue);
    assert_eq!(context("return 6i32", 0)?, NodeContext::LetElseFallback);
    assert_eq!(context("6i32", 0)?, NodeContext::ReturnOperand);
    assert_eq!(context("return z", 0)?, NodeContext::AnonymousFunction);
    assert_eq!(context("Ordered.greater(a b)", 0)?, NodeContext::Function);
    assert_eq!(context("1i32", 0)?, NodeContext::Argument);
    assert_eq!(context("return 7i32", 0)?, NodeContext::Branch);
    assert_eq!(
        context("Ordered.greater(x 1i32)", 0)?,
        NodeContext::ContractPredicate
    );
    assert_eq!(
        context("Result.err(error: E.bad())", 0)?,
        NodeContext::ContractConsequence
    );
    assert_eq!(
        context("return Result.ok(value: x)", 0)?,
        NodeContext::Function
    );
    assert_eq!(context("return pick(8i32)", 0)?, NodeContext::Proc);
    assert_eq!(context("8i32", 0)?, NodeContext::Argument);
    // A `returns` entry is `result`, as a `takes` entry is `parameter`: its
    // name and the names of its type.
    let returns = at(source, "returns r: I32 do let a", 0).start();
    for (start, len) in [(returns + 8, 1), (returns + 11, 3)] {
        let span = vibra_diagnostics::ByteSpan::new(start, start + len);
        let fact = result
            .facts()
            .node(&NodeKey::new(&Arc::from(SOURCE), span))
            .ok_or(format!("no fact at {span:?}"))?;
        assert_eq!(fact.context, exact(NodeContext::Result), "{fact:#?}");
    }
    let taken = at(source, "x: I32} labelled", 0).start() + 3;
    let taken = vibra_diagnostics::ByteSpan::new(taken, taken + 3);
    let fact = result
        .facts()
        .node(&NodeKey::new(&Arc::from(SOURCE), taken))
        .ok_or("no fact for the parameter's type")?;
    assert_eq!(fact.context, exact(NodeContext::Parameter));
    Ok(())
}

/// 05: "`@std.io` is an atom value in an expression and an entity
/// reference in an import".
#[test]
fn an_import_path_is_an_entity_reference() -> Result<(), String> {
    let source = "use @std.io\nfn main returns r: Atom do return @std.io endfn\n";
    let result = check_source(SOURCE, source);
    assert_eq!(
        node(&result, source, "@std.io", 0)?.role,
        exact(NodeRole::EntityReference)
    );
    assert_eq!(
        node(&result, source, "@std.io", 1)?.role,
        exact(NodeRole::AtomValue)
    );
    Ok(())
}

/// 05: "`_` has the discard role and no identity".
#[test]
fn a_discard_has_its_role_and_no_identity() -> Result<(), String> {
    let source = format!(
        "{DOUBLE}fn main returns r: I32 do let _ be (double 1i32) endlet return 0i32 endfn\n"
    );
    let result = clean(&source)?;
    let fact = node(&result, &source, "_", 0)?;
    assert_eq!(fact.role, exact(NodeRole::Discard));
    assert_eq!(fact.identity.status, FactStatus::Unavailable);
    Ok(())
}

/// The identity of the local bound at `span` of the module checked.
fn binder(span: vibra_diagnostics::ByteSpan) -> Identity {
    Identity::Local(format!("binder:{SOURCE}:{}-{}", span.start(), span.end()))
}

/// 05: "A local uses `binder:<sourceId>:<start>-<end>`": the name a `let`
/// binds and its use both have the binder's identity, the role
/// `@localBinding`, and the local's type.
#[test]
fn a_local_use_has_its_binders_identity() -> Result<(), String> {
    let source = "fn main returns r: I32 do let x be 1i32 endlet return x endfn\n";
    let result = clean(source)?;
    let identity = binder(at(source, "x", 0));
    let bound = node(&result, source, "x", 0)?;
    assert_eq!(bound.role, exact(NodeRole::LocalBinding));
    assert_eq!(bound.identity, exact(identity.clone()));
    assert_eq!(bound.context, exact(NodeContext::Function));
    assert_eq!(bound.observed, exact(Type::I32));
    let used = node(&result, source, "x", 1)?;
    assert_eq!(used.role, exact(NodeRole::LocalBinding));
    assert_eq!(used.identity, exact(identity));
    assert_eq!(used.observed, exact(Type::I32));
    Ok(())
}

/// A parameter is a binder, positional or labelled: its own span is its
/// identity, its context is `parameter`, and a use of it refers to it.
#[test]
fn a_parameter_is_a_binder() -> Result<(), String> {
    let source = "fn add takes {n: I32} labelled {k: I32 be 1i32} returns r: I32 do \
                  return (I32.add n k) endfn\n";
    let result = clean(source)?;
    for (name, nth) in [("n", 0), ("k", 0)] {
        let span = at(source, &format!("{name}: I32"), 0);
        let span = vibra_diagnostics::ByteSpan::new(span.start(), span.start() + 1);
        let key = NodeKey::new(&Arc::from(SOURCE), span);
        let fact = result
            .facts()
            .node(&key)
            .ok_or(format!("no fact for `{name}`"))?;
        assert_eq!(fact.role, exact(NodeRole::LocalBinding), "{name}");
        assert_eq!(fact.identity, exact(binder(span)), "{name}");
        assert_eq!(fact.context, exact(NodeContext::Parameter), "{name}");
        assert_eq!(fact.observed, exact(Type::I32), "{name}");
        let use_span = at(source, name, nth + 1);
        let used = result
            .facts()
            .node(&NodeKey::new(&Arc::from(SOURCE), use_span))
            .ok_or(format!("no fact for the use of `{name}`"))?;
        assert_eq!(used.identity, exact(binder(span)), "{name}");
    }
    Ok(())
}

const SHAPE: &str = "type Shape\n  case circle {radius: F64}\n  case empty\nendtype\n";

/// 05 Pattern fact: `case Shape.circle(radius: r)` is `@variant` against
/// `Shape`, binds `r` at `F64`, and resolves to the case `circle`, the
/// identity the construction `Shape.circle(radius: 2.0f64)` names.
#[test]
fn a_variant_pattern_has_its_pattern_fact() -> Result<(), String> {
    let source = format!(
        "{SHAPE}fn area takes {{s: Shape}} returns out: F64 do \
         return match s case (Shape.circle radius = r) r case (Shape.empty) 0.0f64 \
         endmatch endfn\n\
         fn main returns out: Shape do return (Shape.circle radius = 2.0f64) endfn\n"
    );
    let result = clean(&source)?;
    let shape = declared(&result, &source, "Shape")?;
    let construction = node(&result, &source, "Shape.circle(radius: 2.0f64)", 0)?;
    let circle = construction
        .application
        .value
        .as_ref()
        .and_then(|application| application.callee.clone())
        .ok_or("no constructor")?;
    assert_ne!(circle, shape);
    let fact = node(&result, &source, "Shape.circle(radius: r)", 0)?;
    assert_eq!(fact.pattern.status, FactStatus::Exact);
    let pattern = fact.pattern.value.as_ref().ok_or("no pattern fact")?;
    assert_eq!(pattern.kind, super::super::facts::PatternKind::Variant);
    assert!(
        matches!(&pattern.scrutinee_type, Type::Declared(..)),
        "{pattern:#?}"
    );
    let r = at(&source, "r)", 0);
    let r = vibra_diagnostics::ByteSpan::new(r.start(), r.start() + 1);
    assert_eq!(pattern.bindings, [(binder(r), Type::F64)]);
    assert_eq!(pattern.constructor.as_deref(), Some(circle.as_str()));
    let path = node(&result, &source, "Shape.circle", 0)?;
    assert_eq!(path.role, exact(NodeRole::CodeReference));
    assert_eq!(path.identity, exact(Identity::Declaration(circle)));
    let bound = result
        .facts()
        .node(&NodeKey::new(&Arc::from(SOURCE), r))
        .ok_or("no fact for `r`")?;
    assert_eq!(bound.role, exact(NodeRole::LocalBinding));
    assert_eq!(bound.context, exact(NodeContext::Branch));
    Ok(())
}

/// 05 Pattern fact, at every depth: in `case Pair.both(items: {a b})` the
/// variant, the tuple it holds, and the binder the tuple holds each have
/// their own kind, the type they are matched against, and the bindings
/// they hold.
#[test]
fn each_level_of_a_nested_pattern_has_its_pattern_fact() -> Result<(), String> {
    let source = "type Pair\n  case both {items: {I32 I32}}\n  case none\nendtype\n\
                  fn sum takes {p: Pair} returns out: I32 do \
                  return match p case (Pair.both items = {a b}) (I32.add a b) \
                  case (Pair.none) 0i32 endmatch endfn\n";
    let result = clean(source)?;
    let tuple = at(source, "{a b}", 0);
    let a = vibra_diagnostics::ByteSpan::new(tuple.start() + 1, tuple.start() + 2);
    let b = vibra_diagnostics::ByteSpan::new(tuple.start() + 3, tuple.start() + 4);
    let both = [(binder(a), Type::I32), (binder(b), Type::I32)];
    let pattern_of =
        |fact: &NodeFact| -> Result<super::super::facts::PatternFact, String> {
            assert_eq!(fact.pattern.status, FactStatus::Exact, "{fact:#?}");
            fact.pattern
                .value
                .as_deref()
                .cloned()
                .ok_or(format!("no pattern fact: {fact:#?}"))
        };
    let variant = pattern_of(node(&result, source, "Pair.both(items: {a b})", 0)?)?;
    assert_eq!(variant.kind, super::super::facts::PatternKind::Variant);
    assert!(
        matches!(&variant.scrutinee_type, Type::Declared(id, _) if id.name() == "Pair"),
        "{variant:#?}"
    );
    assert_eq!(variant.bindings, both);
    let inner = pattern_of(node(&result, source, "{a b}", 0)?)?;
    assert_eq!(inner.kind, super::super::facts::PatternKind::Tuple);
    assert_eq!(
        inner.scrutinee_type,
        Type::Tuple(vec![Type::I32, Type::I32])
    );
    assert_eq!(inner.bindings, both);
    assert_eq!(inner.constructor, None);
    let leaf = result
        .facts()
        .node(&NodeKey::new(&Arc::from(SOURCE), a))
        .ok_or("no fact for `a`")?;
    let leaf = pattern_of(leaf)?;
    assert_eq!(leaf.kind, super::super::facts::PatternKind::Binding);
    assert_eq!(leaf.scrutinee_type, Type::I32);
    assert_eq!(leaf.bindings, [(binder(a), Type::I32)]);
    Ok(())
}

/// 05 Roles: a type parameter's name in a declaration's parameter list is a
/// binder, `@localBinding` with its own span's identity, and a use of it in
/// a type position is `@localBinding` with that identity: in a signature's
/// `takes` and `returns`, and in a type's body.
#[test]
fn a_type_parameter_is_a_binder() -> Result<(), String> {
    let source = "type Box(T) of {value: T} endtype\n\
                  fn same(U) takes {x: U} returns y: U do return x endfn\n\
                  fn main returns r: I32 do return (same 1i32) endfn\n";
    let result = clean(source)?;
    for (name, uses) in [
        ("T", &[NodeContext::Module][..]),
        ("U", &[NodeContext::Parameter, NodeContext::Result]),
    ] {
        let span = at(source, name, 0);
        let param = node(&result, source, name, 0)?;
        assert_eq!(param.role, exact(NodeRole::LocalBinding), "{name}");
        assert_eq!(param.identity, exact(binder(span)), "{name}");
        assert_eq!(param.context, exact(NodeContext::Module), "{name}");
        for (nth, context) in uses.iter().copied().enumerate() {
            let used = node(&result, source, name, nth + 1)?;
            assert_eq!(used.role, exact(NodeRole::LocalBinding), "{name} {nth}");
            assert_eq!(used.identity, exact(binder(span)), "{name} {nth}");
            assert_eq!(used.context, exact(context), "{name} {nth}");
        }
    }
    Ok(())
}

/// 05 Roles: `Self` in a type position is `@codeReference` to the
/// enclosing declaration: the interface in its member, the type in an
/// `impl` it holds.
#[test]
fn self_is_a_code_reference_to_its_declaration() -> Result<(), String> {
    let result = clean(LOG)?;
    for (nth, declaration) in [(0, "Log"), (1, "Memory")] {
        let fact = node(&result, LOG, "Self", nth)?;
        assert_eq!(fact.role, exact(NodeRole::CodeReference), "{declaration}");
        assert_eq!(
            fact.identity,
            exact(Identity::Declaration(declared(&result, LOG, declaration)?)),
            "{declaration}"
        );
        assert_eq!(fact.context, exact(NodeContext::Parameter), "{declaration}");
    }
    Ok(())
}

/// 05 Roles: `Self` in an `impl` that an interface holds names the type the
/// block implements for, as its target names it, and not the interface: a
/// built-in type is a reference with the identity of its declaration in the
/// library.
#[test]
fn self_in_an_interfaces_impl_names_the_type_implemented_for() -> Result<(), String> {
    let source = "interface Display\n  fn render takes {value: Self} returns text: Str endfn\n\
                  \x20 impl I32\n    fn render takes {value: Self} returns text: Str do \
                  return \"i32\" endfn\n  endimpl\nendinterface\n";
    let result = clean(source)?;
    let target = node(&result, source, "I32", 0)?;
    assert_eq!(target.role, exact(NodeRole::CodeReference));
    assert!(
        matches!(target.identity.value, Some(Identity::Declaration(_))),
        "{target:?}"
    );
    let own = node(&result, source, "Self", 0)?;
    assert_eq!(
        own.identity,
        exact(Identity::Declaration(declared(&result, source, "Display")?))
    );
    let implemented = node(&result, source, "Self", 1)?;
    assert_eq!(implemented.role, exact(NodeRole::CodeReference));
    assert_eq!(implemented.identity, target.identity);
    assert_eq!(implemented.context, exact(NodeContext::Parameter));
    Ok(())
}

/// 05 Roles: in a `given` bound the parameter is `@localBinding` with the
/// type parameter's identity and the interface `@codeReference`, in a
/// callable's and a type's header; an associated type's name where the
/// interface declares it is `@declaration`, and its bare name in a member of
/// the interface or of an `impl` of it is `@codeReference` to that
/// declaration.
#[test]
fn given_bounds_and_associated_types_have_their_roles() -> Result<(), String> {
    let source = "interface Container\n  type Item endtype\n  fn first takes {c: Self} \
                  returns item: Item endfn\nendinterface\n\
                  type Bag of (List I32)\n  impl Container\n    type Item of I32 endtype\n    \
                  fn first takes {c: Self} returns item: Item do return 0i32 endfn\n  \
                  endimpl\nendtype\n\
                  type Holder(E) of {value: E} given {E: Container} endtype\n\
                  fn size(T) takes {x: T} given {T: Container} returns r: I32 do \
                  return 0i32 endfn\n";
    let result = clean(source)?;
    let declaration = node(&result, source, "Item", 0)?;
    assert_eq!(declaration.role, exact(NodeRole::Declaration));
    assert_eq!(declaration.context, exact(NodeContext::Module));
    let Some(Identity::Declaration(item)) = declaration.identity.value.clone() else {
        return Err(format!(
            "`Item` has the identity {:?}",
            declaration.identity
        ));
    };
    for nth in [1, 3] {
        let used = node(&result, source, "Item", nth)?;
        assert_eq!(used.role, exact(NodeRole::CodeReference), "{nth}");
        assert_eq!(
            used.identity,
            exact(Identity::Declaration(item.clone())),
            "{nth}"
        );
        assert_eq!(used.context, exact(NodeContext::Result), "{nth}");
    }
    let container = Identity::Declaration(declared(&result, source, "Container")?);
    for (param, bound) in [("E", 2), ("T", 3)] {
        let binder = binder(at(source, param, 0));
        let named = node(&result, source, param, 2)?;
        assert_eq!(named.role, exact(NodeRole::LocalBinding), "{param}");
        assert_eq!(named.identity, exact(binder), "{param}");
        assert_eq!(named.context, exact(NodeContext::Module), "{param}");
        let interface = node(&result, source, "Container", bound)?;
        assert_eq!(interface.role, exact(NodeRole::CodeReference), "{param}");
        assert_eq!(interface.identity, exact(container.clone()), "{param}");
        assert_eq!(interface.context, exact(NodeContext::Module), "{param}");
    }
    Ok(())
}

/// Ruling 2: a use of a function is `@codeReference` with the function's
/// identity, in the context of the expression it heads.
#[test]
fn a_use_of_a_function_is_a_code_reference() -> Result<(), String> {
    let source =
        format!("{DOUBLE}fn main returns r: I32 do return (double 2i32) endfn\n");
    let result = clean(&source)?;
    let fact = node(&result, &source, "double", 1)?;
    assert_eq!(fact.role, exact(NodeRole::CodeReference));
    assert_eq!(
        fact.identity,
        exact(Identity::Declaration(declared(&result, &source, "double")?))
    );
    assert_eq!(fact.context, exact(NodeContext::ReturnOperand));
    Ok(())
}

/// Ruling 2: a type named in a type position is `@codeReference` with the
/// type's identity: `parameter` in a `takes` entry, `result` in `returns`.
#[test]
fn a_type_in_a_type_position_is_a_code_reference() -> Result<(), String> {
    let source = "type UserId of U64 endtype\n\
                  fn same takes {u: UserId} returns r: UserId do return u endfn\n";
    let result = clean(source)?;
    let identity = Identity::Declaration(declared(&result, source, "UserId")?);
    let taken = node(&result, source, "UserId", 1)?;
    assert_eq!(taken.role, exact(NodeRole::CodeReference));
    assert_eq!(taken.identity, exact(identity.clone()));
    assert_eq!(taken.context, exact(NodeContext::Parameter));
    let returned = node(&result, source, "UserId", 2)?;
    assert_eq!(returned.role, exact(NodeRole::CodeReference));
    assert_eq!(returned.identity, exact(identity));
    assert_eq!(returned.context, exact(NodeContext::Result));
    Ok(())
}

/// Ruling 2: a use of a variant is `@codeReference` with the case's
/// identity, the one a pattern of the case resolves to.
#[test]
fn a_use_of_a_variant_is_a_code_reference() -> Result<(), String> {
    let source = "type Color\n  case red\n  case blue\nendtype\n\
                  fn main returns c: Color do return (Color.red) endfn\n\
                  fn warm takes {c: Color} returns w: Bool do \
                  return match c case Color.red true case Color.blue false endmatch endfn\n";
    let result = clean(source)?;
    let color = declared(&result, source, "Color")?;
    let used = node(&result, source, "Color.red", 0)?;
    assert_eq!(used.role, exact(NodeRole::CodeReference));
    let Some(Identity::Declaration(red)) = &used.identity.value else {
        return Err(format!("{used:#?}"));
    };
    assert_eq!(used.identity.status, FactStatus::Exact);
    assert_ne!(red, &color);
    let pattern = node(&result, source, "Color.red", 1)?;
    assert_eq!(pattern.role, exact(NodeRole::CodeReference));
    assert_eq!(pattern.identity, used.identity);
    Ok(())
}

const LOG: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void \
                   endproc\nendinterface\n\
                   type Memory of {lines: (List Str)}\n  impl Log\n    proc append \
                   takes {log: Self entry: Str} returns done: Void do return void \
                   endproc\n  endimpl\nendtype\n";

/// 05: "A `performs` entry resolves a name to an interface": the entry is
/// `@codeReference` with the interface's identity.
#[test]
fn a_performs_entry_is_a_code_reference() -> Result<(), String> {
    let source = format!(
        "{LOG}proc note takes {{m: Memory}} returns done: Void performs {{Log}} do \
         return await (Log.append m \"x\") endproc\n"
    );
    let result = clean(&source)?;
    let start = at(&source, "{Log}", 0).start() + 1;
    let span = vibra_diagnostics::ByteSpan::new(start, start + 3);
    let entry = result
        .facts()
        .node(&NodeKey::new(&Arc::from(SOURCE), span))
        .ok_or("no fact for the entry")?;
    assert_eq!(entry.role, exact(NodeRole::CodeReference));
    assert_eq!(
        entry.identity,
        exact(Identity::Declaration(declared(&result, &source, "Log")?))
    );
    Ok(())
}

/// A header's fact by itself: the declared name is `@declaration` with the
/// declaration's identity and its signature, each `exact`.
#[test]
fn a_header_has_its_declaration_fact() -> Result<(), String> {
    let result = clean(DOUBLE)?;
    let fact = node(&result, DOUBLE, "double", 0)?;
    assert_eq!(fact.role, exact(NodeRole::Declaration));
    assert_eq!(fact.context, exact(NodeContext::Module));
    assert_eq!(fact.identity.status, FactStatus::Exact);
    assert!(
        matches!(&fact.identity.value, Some(Identity::Declaration(identity)) if !identity.is_empty()),
        "{fact:#?}"
    );
    assert_eq!(fact.observed.status, FactStatus::Exact);
    assert!(
        matches!(fact.observed.value, Some(Type::Fn(_))),
        "{fact:#?}"
    );
    Ok(())
}

/// 05: "An `await` is reported separately, with the plan's type, its
/// complete row": the `await` fact's type, as encoded, holds the plan's row.
#[test]
fn an_awaited_plan_holds_its_row() -> Result<(), String> {
    let source = format!(
        "{LOG}proc note takes {{m: Memory}} returns done: Void performs {{Log}} do \
         return await (Log.append m \"x\") endproc\n"
    );
    let result = clean(&source)?;
    let awaited = node(&result, &source, "await Log.append(m \"x\")", 0)?;
    assert_eq!(awaited.awaited.status, FactStatus::Exact);
    let plan = awaited.awaited.value.as_ref().ok_or("no plan")?;
    let encoded =
        vibra_ir::encode_open_type(plan).map_err(|error| format!("{error:?}"))?;
    let log = declared(&result, &source, "Log")?;
    assert!(encoded.contains(&log), "{encoded} names no {log}");
    Ok(())
}

// ---------------------------------------------------------------------------
// Step 28 (RQ-01): the facts of what resolved survive an error elsewhere.

/// The sound module of RQ-01: one function whose facts are all exact.
const SOUND: &str =
    "fn main returns r: I32 do\n  let a be 1i32 endlet\n  return a\nendfn\n";

/// The source identity of the sound module of a [`super::workspace`].
const SOUND_ID: &str = "src/app/sound.vib";

/// The facts of the `nth` occurrence of `needle` in the module `source_id`
/// of text `text`.
fn fact_in<'r>(
    result: &'r CheckResult,
    source_id: &str,
    text: &str,
    needle: &str,
    nth: usize,
) -> Result<&'r NodeFact, String> {
    let key = NodeKey::new(&Arc::from(source_id), at(text, needle, nth));
    result
        .facts()
        .node(&key)
        .ok_or_else(|| format!("no fact for `{needle}` in {source_id}"))
}

/// The facts of the `a` that `return a` returns in the sound module of
/// text `text`.
fn returned<'r>(result: &'r CheckResult, text: &str) -> Result<&'r NodeFact, String> {
    let start = at(text, "return a", 0).start() + "return ".len();
    let key = NodeKey::new(
        &Arc::from(SOUND_ID),
        vibra_diagnostics::ByteSpan::new(start, start + 1),
    );
    result
        .facts()
        .node(&key)
        .ok_or_else(|| "no fact for the returned `a`".to_owned())
}

/// The check, recording its facts, of the sound module beside `broken`,
/// which MUST fail to resolve; the check without facts reports the same
/// diagnostics, so `vibra check` is unchanged. The checked edges of the
/// sound module are those it has alone: an error that no choice of it is
/// computed from removes none.
fn beside(broken: &str) -> Result<CheckResult, String> {
    let modules = [("@app.sound", SOUND), ("@app.broken", broken)];
    let result = super::workspace(&modules, &[], &["@app"])?;
    let bare = crate::without_facts(|| super::workspace(&modules, &[], &["@app"]))?;
    if !result.has_errors() {
        return Err(format!("{broken} resolves"));
    }
    assert_eq!(result.diagnostics(), bare.diagnostics(), "{broken}");
    assert!(result.module_set().is_none() && result.types_document().is_none());
    let alone = super::workspace(&[("@app.sound", SOUND)], &[], &["@app"])?;
    let sound = |edges: &[crate::CheckedEdge]| {
        edges
            .iter()
            .filter(|edge| edge.site.source_id.as_ref() == SOUND_ID)
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sound(result.checked_edges()),
        sound(alone.checked_edges()),
        "{broken}"
    );
    Ok(result)
}

/// What one check says of each body, by its declaration's identity: its
/// verdict, its signature record, whether the declaration is sound and its
/// header decided, and its ceiling and performed rows.
type BodyStanding = (
    Option<BodyVerdict>,
    Option<String>,
    bool,
    bool,
    Fact<vibra_ir::Row>,
    Fact<vibra_ir::Row>,
);

/// [`BodyStanding`] of every body of `result` that has an identity.
fn standings(result: &CheckResult) -> std::collections::BTreeMap<String, BodyStanding> {
    let facts = result.facts();
    facts
        .effects()
        .iter()
        .filter_map(|body| {
            let identity = body.identity.clone()?;
            Some((
                identity.clone(),
                (
                    facts.verdict(&identity),
                    facts.signature(&identity).map(str::to_owned),
                    facts.sound(&body.source_id, body.span),
                    facts.decided(&body.source_id, body.span),
                    body.ceiling.clone(),
                    body.performed.clone(),
                ),
            ))
        })
        .collect()
}

/// `CheckResult::decided`, the general test: an error is decided when the
/// checker, reporting it, checks the text as written, dropping, replacing,
/// and retyping nothing, so every body stands as it does in the text
/// repaired. The repeated root and the missing required import pass it;
/// `@type.redundantImplementation` on `impl Any` does not, since the
/// checker drops the block it reports.
#[test]
fn a_decided_error_leaves_every_body_as_the_repaired_text() -> Result<(), String> {
    const LOG: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\nendinterface\n\n";
    let row = |row: &str| {
        format!(
            "{LOG}proc p takes {{log: Log}} returns d: Void performs {row} do\n  return await (Log.append log \"x\")\nendproc\n"
        )
    };
    const TEST: &str = "test \"starts\"\n  do\nendtest\n";
    let imported = format!("use @std.assert\n\n{TEST}");
    let (repeated, single) = (row("{Log Log}"), row("{Log}"));
    let cases = [
        (
            "a repeated root",
            vibra_diagnostics::DiagnosticCode::EffectDuplicateRoot,
            [("@app.keep", repeated.as_str())],
            [("@tests.smoke", imported.as_str())],
            [("@app.keep", single.as_str())],
            [("@tests.smoke", imported.as_str())],
        ),
        (
            "a missing required import",
            vibra_diagnostics::DiagnosticCode::ModuleMissingRequiredImport,
            [("@app.keep", single.as_str())],
            [("@tests.smoke", TEST)],
            [("@app.keep", single.as_str())],
            [("@tests.smoke", imported.as_str())],
        ),
    ];
    for (kind, code, app, tests, repaired_app, repaired_tests) in cases {
        let written = super::workspace(&app, &tests, &["@app", "@tests"])?;
        let repaired =
            super::workspace(&repaired_app, &repaired_tests, &["@app", "@tests"])?;
        assert!(
            !repaired.has_errors(),
            "{kind}: {:?}",
            repaired.diagnostics()
        );
        let errors = written
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .collect::<Vec<_>>();
        assert!(
            !errors.is_empty() && errors.iter().all(|error| error.code() == code),
            "{kind}: {errors:?}"
        );
        assert!(
            errors.iter().all(|error| written.decided().contains(error)),
            "{kind}: {:?}",
            written.decided()
        );
        let found = standings(&written);
        assert!(!found.is_empty(), "{kind}");
        assert_eq!(found, standings(&repaired), "{kind}");
        for (identity, (verdict, signature, sound, decided, _, _)) in &found {
            assert_eq!(*verdict, Some(BodyVerdict::Accepted), "{kind}: {identity}");
            assert!(
                signature.is_some() && *sound && *decided,
                "{kind}: {identity}"
            );
        }
    }
    let redundant = "type Box of {a: I32}\n  impl Any\n  endimpl\nendtype\n";
    let written = super::workspace(&[("@app.keep", redundant)], &[], &["@app"])?;
    let reported = written
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic.code()
                == vibra_diagnostics::DiagnosticCode::TypeRedundantImplementation
        })
        .collect::<Vec<_>>();
    assert_eq!(reported.len(), 1, "{:?}", written.diagnostics());
    assert!(written.decided().is_empty(), "{:?}", written.decided());
    Ok(())
}
/// The five kinds of broken module of RQ-01, each beside the sound one.
const BROKEN: [(&str, &str); 5] = [
    (
        "an unknown name",
        "fn bad returns r: I32 do\n  return nope\nendfn\n",
    ),
    ("a missing import", "use @app.missing.Thing\n"),
    (
        "a redeclaration",
        "fn bad returns r: I32 do return 1i32 endfn\n\nfn bad returns r: I32 do return 2i32 endfn\n",
    ),
    (
        "a syntax error",
        "fn bad returns r: I32 do\n  return (1i32\nendfn\n",
    ),
    (
        "an unknown type",
        "fn bad returns r: Nope do\n  return 1i32\nendfn\n",
    ),
];

/// RQ-01, 05: "A complete fact stays `exact` beside an unrelated broken
/// module"; 07: "Later phases use the valid subtrees". Beside a module that
/// does not resolve, the sound module's facts, its body's rows, and its
/// signature record are exact.
#[test]
fn a_sound_module_keeps_its_facts_beside_one_that_does_not_resolve()
-> Result<(), String> {
    for (kind, broken) in BROKEN {
        let result = beside(broken)?;
        let used = returned(&result, SOUND)?;
        assert_eq!(used.role, exact(NodeRole::LocalBinding), "{kind}");
        assert_eq!(used.context, exact(NodeContext::ReturnOperand), "{kind}");
        assert_eq!(used.observed, exact(Type::I32), "{kind}");
        assert_eq!(used.expected, exact((Type::I32, true)), "{kind}");
        let main = declared(&result, SOUND, "main").or_else(|_| {
            let fact = fact_in(&result, SOUND_ID, SOUND, "main", 0)?;
            match &fact.identity.value {
                Some(Identity::Declaration(identity)) => Ok(identity.clone()),
                other => Err(format!("{kind}: `main` is {other:?}")),
            }
        })?;
        let body = result
            .facts()
            .effects()
            .iter()
            .find(|body| body.identity.as_deref() == Some(main.as_str()))
            .ok_or_else(|| format!("{kind}: no body of main"))?;
        assert_eq!(body.performed.status, FactStatus::Exact, "{kind}");
        assert_eq!(body.ceiling.status, FactStatus::Exact, "{kind}");
        assert_eq!(result.facts().verdict(&main), Some(BodyVerdict::Accepted));
        assert!(result.facts().signature(&main).is_some(), "{kind}");
        let span = at(SOUND, SOUND.trim_end(), 0);
        assert!(result.facts().known(SOUND_ID, span), "{kind}");
        assert!(result.facts().sound(SOUND_ID, span), "{kind}");
    }
    Ok(())
}

/// RQ-01, 07: "A valid node beside a recovery stays exact". In one module,
/// a procedure after one whose body has a syntax error keeps its facts; the
/// broken one has none, since the checker cannot tell which rest on the
/// error.
#[test]
fn a_sound_declaration_keeps_its_facts_beside_a_broken_one() -> Result<(), String> {
    let text = format!(
        "fn bad returns r: I32 do\n  let x be endlet\n  return 2i32\nendfn\n\n{SOUND}"
    );
    let modules = [("@app.sound", text.as_str())];
    let result = super::workspace(&modules, &[], &["@app"])?;
    assert!(result.has_errors());
    let used = returned(&result, &text)?;
    assert_eq!(used.observed, exact(Type::I32));
    assert_eq!(used.role, exact(NodeRole::LocalBinding));
    let literal = fact_in(&result, SOUND_ID, &text, "1i32", 0)?;
    assert_eq!(literal.observed, exact(Type::I32));
    let inside = fact_in(&result, SOUND_ID, &text, "2i32", 0)?;
    assert_eq!(
        *inside,
        NodeFact {
            enclosing: inside.enclosing.clone(),
            ..NodeFact::default()
        }
    );
    let bad = at(&text, "fn bad", 0);
    assert!(!result.facts().known(SOUND_ID, bad));
    Ok(())
}

/// RQ-01: a declaration that reads the signature of a broken one has no
/// `exact` fact that rests on it: a caller of a function whose result type
/// is unknown has no fact at all, while a function that does not read it
/// keeps its own.
#[test]
fn a_caller_of_a_broken_signature_has_no_exact_fact() -> Result<(), String> {
    let text = "fn bad returns r: Nope do\n  return 1i32\nendfn\n\n\
                fn caller returns r: I32 do\n  let k be (bad) endlet\n  return 2i32\nendfn\n\n\
                fn other returns r: I32 do\n  return 3i32\nendfn\n";
    let modules = [("@app.sound", text)];
    let result = super::workspace(&modules, &[], &["@app"])?;
    assert!(result.has_errors());
    for needle in ["bad()", "2i32", "k be"] {
        let span = at(text, needle, 0);
        assert!(!result.facts().known(SOUND_ID, span), "{needle}");
        let exact_fact = result.facts().nodes().any(|(key, fact)| {
            key.source_id.as_ref() == SOUND_ID
                && at(text, "fn caller", 0).start() <= key.span.start()
                && key.span.end() <= at(text, "fn other", 0).start()
                && [
                    fact.role.status,
                    fact.context.status,
                    fact.observed.status,
                    fact.identity.status,
                ]
                .contains(&FactStatus::Exact)
        });
        assert!(!exact_fact, "{needle}");
    }
    let three = fact_in(&result, SOUND_ID, text, "3i32", 0)?;
    assert_eq!(three.observed, exact(Type::I32));
    Ok(())
}

/// RQ-01 and probe P09: a body fault breaks no signature, so the caller of
/// a function whose body does not resolve keeps its facts.
#[test]
fn a_caller_of_a_broken_body_keeps_its_facts() -> Result<(), String> {
    let text = "fn bad returns r: I32 do\n  return nope\nendfn\n\n\
                fn caller returns r: I32 do\n  return (bad)\nendfn\n";
    let modules = [("@app.sound", text)];
    let result = super::workspace(&modules, &[], &["@app"])?;
    assert!(result.has_errors());
    let call = fact_in(&result, SOUND_ID, text, "bad()", 0)?;
    assert_eq!(call.observed, exact(Type::I32));
    assert_eq!(call.application.status, FactStatus::Exact);
    assert!(!result.facts().known(SOUND_ID, at(text, "nope", 0)));
    Ok(())
}

// ---------------------------------------------------------------------------
// Step 28 (RQ-02): a fact computed from a recovered fact is at most
// recovered.

/// The probe of RQ-02: two calls whose `T` the checker cannot decide, the
/// binders they initialize, and what is computed from them.
const UNDECIDED: &str = "fn pick(T) takes {a: T b: T} returns r: T do\n  return a\nendfn\n\n\
                         fn main takes {p: I32} returns r: I32 do\n  \
                         let y be (pick 1i32 \"x\") endlet\n  \
                         let w be (pick \"x\" 1i32) endlet\n  \
                         let z be (I32.add y p) endlet\n  \
                         return z\nendfn\n";

/// The fact of the one-letter name at `offset` letters past the `nth`
/// occurrence of `needle` in `source`.
fn letter<'r>(
    result: &'r CheckResult,
    source: &str,
    needle: &str,
    offset: usize,
) -> Result<&'r NodeFact, String> {
    let start = at(source, needle, 0).start() + offset;
    let key = NodeKey::new(
        &Arc::from(SOURCE),
        vibra_diagnostics::ByteSpan::new(start, start + 1),
    );
    result
        .facts()
        .node(&key)
        .ok_or_else(|| format!("no fact at `{needle}` + {offset}"))
}

/// Whether `fact` is `recovered` with a value.
fn recovered<T>(fact: &Fact<T>) -> bool {
    fact.status == FactStatus::Recovered && fact.value.is_some()
}

/// RQ-02, 05: "An incomplete fact is `recovered`; it is not an exact lower
/// bound." The five positions of the finding: the undecided call, the two
/// binders the undecided calls initialize, the use of `y`, the application
/// that reads it, and the binder `z` it initializes are each `recovered`;
/// what does not rest on them stays exact.
#[test]
fn a_fact_computed_from_a_recovered_fact_is_recovered() -> Result<(), String> {
    let result = check_source(SOURCE, UNDECIDED);
    assert!(result.has_errors());
    let call = node(&result, UNDECIDED, "pick(1i32 \"x\")", 0)?;
    assert!(recovered(&call.observed), "{call:#?}");
    for (needle, offset) in [("let y", 4), ("let w", 4), ("add(y", 4), ("let z", 4)] {
        let fact = letter(&result, UNDECIDED, needle, offset)?;
        assert!(recovered(&fact.observed), "{needle}: {fact:#?}");
        assert_eq!(fact.role, exact(NodeRole::LocalBinding), "{needle}");
        assert_eq!(fact.identity.status, FactStatus::Exact, "{needle}");
    }
    let add = node(&result, UNDECIDED, "I32.add(y p)", 0)?;
    assert!(recovered(&add.observed), "{add:#?}");
    assert!(recovered(&add.application), "{add:#?}");
    let used = letter(&result, UNDECIDED, "return z", 7)?;
    assert!(recovered(&used.observed), "{used:#?}");
    let p = letter(&result, UNDECIDED, "y p)", 2)?;
    assert_eq!(p.observed, exact(Type::I32));
    Ok(())
}

/// RQ-02: a chain of three `let`s from an undecided call: each binder, and
/// the use that ends the chain, is `recovered`. A `let` with a written type
/// binds the written type, which rests on nothing.
#[test]
fn a_chain_of_lets_keeps_the_recovered_status() -> Result<(), String> {
    let source = "fn pick(T) takes {a: T b: T} returns r: T do\n  return a\nendfn\n\n\
                  fn main returns r: I32 do\n  \
                  let a be (pick 1i32 \"x\") endlet\n  \
                  let b be a endlet\n  \
                  let c be b endlet\n  \
                  let d: I32 be c endlet\n  \
                  return c\nendfn\n";
    let result = check_source(SOURCE, source);
    assert!(result.has_errors());
    for needle in ["let a", "let b", "let c"] {
        let fact = letter(&result, source, needle, 4)?;
        assert!(recovered(&fact.observed), "{needle}: {fact:#?}");
    }
    for (needle, offset) in [("be a", 3), ("be b", 3), ("return c", 7)] {
        let fact = letter(&result, source, needle, offset)?;
        assert!(recovered(&fact.observed), "{needle}: {fact:#?}");
    }
    let written = letter(&result, source, "let d", 4)?;
    assert_eq!(written.observed, exact(Type::I32));
    Ok(())
}

// ---------------------------------------------------------------------------
// Step 28 (RQ-12): a choice in a test body is an edge from the test.

/// RQ-12, Q5: "every checked edge: a choice the checker makes that the
/// source does not spell". The static dispatch of `Shown.render` in a test
/// is an edge from the test, as the same call in a function is from the
/// function: the two have the same kinds and targets.
#[test]
fn a_choice_in_a_test_is_an_edge_from_the_test() -> Result<(), String> {
    let app = "interface Shown\n  visibility @public\n  \
               fn render takes {value: Self} returns text: Str endfn\nendinterface\n\n\
               type User of {name: Str}\n  visibility @public\n  impl Shown\n    \
               fn render takes {value: Self} returns text: Str do\n      \
               return value.name\n    endfn\n  endimpl\nendtype\n\n\
               fn viaStatic takes {u: User} returns text: Str do\n  \
               return (Shown.render u)\nendfn\n";
    let tests = "use @std.assert\n\nuse @app.main.Shown\n\n\
                 use @app.main.User\n\n\
                 test \"renders\" do\n  \
                 (assert.true (Equatable.equal (Shown.render (User name = \"a\")) \"a\"))\nendtest\n";
    let result = super::workspace(
        &[("@app.main", app)],
        &[("@tests.main", tests)],
        &["@app", "@tests"],
    )?;
    assert!(!result.has_errors(), "{:#?}", result.diagnostics());
    let identity = |module: &str, kind: &str, name: &str| {
        vibra_resolve::declaration_identity("hello", "0.1.0", module, "", kind, name)
    };
    let function = identity("@app.main", "@fn", "viaStatic");
    let test = identity("@tests.main", "@test", "renders");
    let edges = |from: &str, text: &str| {
        let call = at(text, "Shown.render(", 0);
        result
            .checked_edges()
            .iter()
            .filter(|edge| edge.from == from && edge.site.span.start() == call.start())
            .map(|edge| (edge.kind, edge.to.clone()))
            .collect::<Vec<_>>()
    };
    let from_function = edges(&function, app);
    assert_eq!(from_function.len(), 2, "{:#?}", result.checked_edges());
    assert_eq!(
        edges(&test, tests),
        from_function,
        "{:#?}",
        result.checked_edges()
    );
    Ok(())
}

/// The identity the checker recorded for the name at the `nth` occurrence
/// of `needle` in `source`.
fn identity_at(
    result: &CheckResult,
    source: &str,
    needle: &str,
    nth: usize,
) -> Result<String, String> {
    match &node(result, source, needle, nth)?.identity.value {
        Some(Identity::Declaration(identity)) => Ok(identity.clone()),
        other => Err(format!("`{needle}` #{nth} has the identity {other:?}")),
    }
}

/// An interface with an abstract member and a default one, implemented by
/// two types.
const IMPLEMENTED: &str = "interface Shape
  fn area
    takes {value: Self}
    returns n: I32
  endfn
  fn twice
    takes {value: Self}
    returns n: I32
    do
      return (I32.add (Shape.area value) (Shape.area value))
  endfn
endinterface

type Square of I32
  impl Shape
    fn area
      takes {value: Self}
      returns n: I32
      do
        return 4i32
    endfn
  endimpl
endtype

type Circle of I32
  impl Shape
    fn area
      takes {value: Self}
      returns n: I32
      do
        return 3i32
    endfn
  endimpl
endtype
";

/// Step 30, follow-up: the checker records, for each member of an `impl`,
/// the interface member it pairs it with, reachable from either identity;
/// a default member no `impl` supplies has no implementer.
#[test]
fn each_impl_member_names_the_interface_member_it_implements() -> Result<(), String> {
    let result = clean(IMPLEMENTED)?;
    let facts = result.facts();
    let area = identity_at(&result, IMPLEMENTED, "area", 0)?;
    let square = identity_at(&result, IMPLEMENTED, "area", 3)?;
    let circle = identity_at(&result, IMPLEMENTED, "area", 4)?;
    let twice = identity_at(&result, IMPLEMENTED, "twice", 0)?;
    assert_ne!(square, circle);
    assert_eq!(facts.implemented(&square), Some(area.as_str()));
    assert_eq!(facts.implemented(&circle), Some(area.as_str()));
    let mut both = vec![square.as_str(), circle.as_str()];
    both.sort_unstable();
    assert_eq!(facts.implementers(&area), both);
    assert_eq!(facts.implemented(&area), None);
    assert!(facts.implementers(&twice).is_empty());
    Ok(())
}

/// Step 30, follow-up: a member with a recovered header, which has no
/// name, and a member the interface does not declare are paired with
/// nothing; the record exists only where the pairing is decided.
#[test]
fn an_unpaired_impl_member_has_no_record() -> Result<(), String> {
    let source = IMPLEMENTED
        .replacen("    fn area\n      takes {value: Self}\n      returns n: I32\n      do\n        return 3i32", "    fn\n      takes {value: Self}\n      returns n: I32\n      do\n        return 3i32", 1)
        .replacen("  endimpl\nendtype\n\ntype Circle", "    fn perimeter\n      takes {value: Self}\n      returns n: I32\n      do\n        return 8i32\n    endfn\n  endimpl\nendtype\n\ntype Circle", 1);
    assert_ne!(source, IMPLEMENTED);
    let result = check_source(SOURCE, &source);
    let facts = result.facts();
    let area = identity_at(&result, &source, "area", 0)?;
    let square = identity_at(&result, &source, "area", 3)?;
    assert_eq!(facts.implementers(&area), [square.as_str()]);
    let perimeter = identity_at(&result, &source, "perimeter", 0)?;
    assert_eq!(facts.implemented(&perimeter), None);
    Ok(())
}

/// 05 "Claim and witness": what decides is what the checker did at an
/// error's site, never its code. A `@tool.unavailable` at a header the
/// checker did not record as written is a recovery like any other: the
/// header is not decided. The same error, listed as one at whose site every
/// fact is as written, leaves it decided. No
/// text the reader and the resolver accept reaches such a site except as
/// the cascade of another error, so its diagnostic is handed to the
/// recording.
#[test]
fn an_unavailable_header_is_undecided_unless_recorded_as_written() -> Result<(), String>
{
    use vibra_diagnostics::{Diagnostic, DiagnosticCode};
    use vibra_resolve::{PackageId, ResolveInput, SourceModule, SourceUnit, UnitKind};
    let source = "fn bad takes {n: I32} returns r: I32 do\n  return n\nendfn\n";
    clean(source)?;
    let stdlib = crate::stdlib::load_stdlib().map_err(|error| error.to_string())?;
    let resolution = vibra_resolve::resolve(&ResolveInput::new(
        PackageId::new(super::super::SOURCE_PACKAGE, super::super::SOURCE_VERSION),
        vec![SourceUnit::new(
            super::super::SOURCE_UNIT,
            UnitKind::Lib,
            vec![SourceModule::new(
                super::super::SOURCE_MODULE,
                SOURCE,
                source.as_bytes().to_vec(),
            )],
        )],
        stdlib.overlay().embedded_unit(),
    ));
    let span = resolution
        .declarations()
        .iter()
        .find(|declaration| declaration.anchor().name() == "bad")
        .map(vibra_resolve::ResolvedDeclaration::span)
        .ok_or("no declaration `bad`")?;
    let unavailable = Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        span,
        "this header is not supported by this checker yet",
    )
    .with_source_id(SOURCE);
    let diagnostics = [unavailable];
    let standing = |exact: &[Diagnostic]| {
        let facts =
            super::super::facts::begin().finish(&diagnostics, &[], exact, &resolution);
        facts.decided(SOURCE, span)
    };
    assert!(!standing(&[]));
    assert!(standing(&diagnostics));
    Ok(())
}
