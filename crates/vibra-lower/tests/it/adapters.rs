//! The adapters of `Iter` (`docs/spec/02-type-system.md`, "Iteration";
//! `docs/spec/06-runtime.md`, "Character, sequence and dictionary
//! operations"): `map`, `filter`, `skip` and `take` call `next` on their
//! source, and their callback, only when a consumer asks them for a result.
//!
//! Each program runs on the reference interpreter and on the stepper at both
//! quotas. A pure program cannot count its own calls, so the stepper records the
//! functions entered: a source enters `pull` once for each call of its `next`,
//! the exhausted one included, and each callback is a function of its own.

use std::cell::RefCell;

use vibra_exec::Program;
use vibra_ir::{Trap, Value};
use vibra_lower::lower;
use vibra_nexus::entry::Rooted;
use vibra_nexus::{Code, Context, Outcome, Step, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use crate::guards::watched;
use crate::source::agrees;
use crate::support::{LIMIT, Refusing, checked};

/// `Naturals` has no end; `Range` holds the numbers from `at` below `end`.
const SOURCES: &str = "
fn pull takes {n: U64} returns r: U64 do return n endfn
type Naturals of U64
  impl Iter
    type Item of U64 endtype
    fn next takes {value: Self} returns step: (Option {Item Self}) do
      let (Naturals at) be value endlet
      let n be (pull at) endlet
      return (Option.some value = {n (Naturals (U64.add n 1u64))})
    endfn
  endimpl
endtype
type Range of {at: U64 end: U64}
  impl Iter
    type Item of U64 endtype
    fn next takes {value: Self} returns step: (Option {Item Self}) do
      let n be (pull value.at) endlet
      if (Equatable.equal n value.end) then return (Option.none)
      else return (Option.some value = {n (Range at = (U64.add n 1u64) end = value.end)})
      endif
    endfn
  endimpl
endtype
fn double takes {n: U64} returns r: U64 do return (U64.mul n 2u64) endfn
fn fourth takes {n: U64} returns r: Bool do
  match (U64.remChecked n 4u64)
    case (Result.ok value = 0u64) return true
    case _ return false
  endmatch
endfn
fn never takes {n: U64} returns r: Bool do return false endfn
";

const MARKS: [&str; 5] = ["pull", "double", "fourth", "never", "slow"];

fn numbers(items: &[u64]) -> Value {
    Value::List(items.iter().copied().map(Value::U64).collect())
}

/// The program of `rest` beside [`SOURCES`] gives `expected`, and enters the
/// functions of [`MARKS`] in the order of `entered`, separated by spaces.
#[track_caller]
fn enters(rest: &str, expected: Value, entered: &str) -> Program {
    let program = agrees(&format!("{SOURCES}{rest}"), expected);
    let entered: Vec<&str> = entered.split_whitespace().collect();
    watched(&program, &MARKS, &entered);
    program
}

/// `expression`, a `List(U64)`.
#[track_caller]
fn collects(expression: &str, expected: &[u64], entered: &str) {
    enters(
        &format!("fn sample returns r: (List U64) do return {expression} endfn"),
        numbers(expected),
        entered,
    );
}

/// One result of a chain of `skip`, `map` and `filter` over an endless source
/// enters what it takes to reach that result, and the next result, asked of
/// the remainder, goes on after it: nothing is entered twice, the items the
/// filter rejected included.
#[test]
fn one_result_enters_only_what_reaches_it() {
    let chain = "fn chain returns r: (Iter Item = U64) do
        return (Iter.filter (Iter.map (Iter.skip (Naturals 0u64) 1u64) double) fourth)
      endfn";
    // 0 is skipped; 1 doubles to 2, which is rejected; 2 doubles to 4.
    let first = "pull pull double fourth pull double fourth";
    enters(
        &format!(
            "{chain}
            fn sample returns r: U64 do
              let (Option.some value = {{item _}}) be (Iter.next (chain)) else return 0u64 endlet
              return item
            endfn"
        ),
        Value::U64(4),
        first,
    );
    // 3 doubles to 6, which is rejected; 4 doubles to 8.
    enters(
        &format!(
            "{chain}
            fn sample returns r: (List U64) do
              let (Option.some value = {{one rest}}) be (Iter.next (chain)) else return [] endlet
              let (Option.some value = {{two _}}) be (Iter.next rest) else return [] endlet
              return [one two]
            endfn"
        ),
        numbers(&[4, 8]),
        &format!("{first} pull double fourth pull double fourth"),
    );
}

/// Building an adapter, over a source or over another adapter, enters neither
/// the source nor a callback; one that is never pulled is released unused.
#[test]
fn an_unused_adapter_enters_nothing() {
    enters(
        "fn sample returns r: U8 do
          let mapped be (Iter.map (Naturals 0u64) double) endlet
          let _ be (Iter.filter mapped fourth) endlet
          let _ be (Iter.skip mapped 3u64) endlet
          let _ be (Iter.take mapped 3u64) endlet
          return 7u8
        endfn",
        Value::U8(7),
        "",
    );
}

/// `take` of zero asks its source for nothing: not an endless source, and not
/// a filter over one that accepts no item, whose `next` would never end.
#[test]
fn take_zero_never_touches_its_source() {
    collects("Iter.collect(Iter.take(Naturals(0u64) 0u64))", &[], "");
    collects(
        "Iter.collect(Iter.take(Iter.filter(Naturals(0u64) never) 0u64))",
        &[],
        "",
    );
    // A map over it has no item to call its callback with.
    collects(
        "Iter.collect(Iter.map(Iter.take(Naturals(0u64) 0u64) double))",
        &[],
        "",
    );
}

/// A consumer that has what it asked for pulls no more: `collect` asks `take`
/// once past its last item, and `take` answers without its source.
#[test]
fn a_stopped_consumer_pulls_no_more() {
    collects(
        "Iter.collect(Iter.take(Iter.map(Naturals(5u64) double) 2u64))",
        &[10, 12],
        "pull double pull double",
    );
    // The bound inside the chain: the callback runs for the bounded items.
    collects(
        "Iter.collect(Iter.map(Iter.take(Naturals(5u64) 2u64) double))",
        &[10, 12],
        "pull double pull double",
    );
}

/// A source that ends before its consumer does ends every adapter over it,
/// and the end enters no callback.
#[test]
fn exhaustion_ends_a_partial_chain() {
    collects(
        "Iter.collect(Iter.take(Iter.map(Range(at: 0u64 end: 2u64) double) 5u64))",
        &[0, 2],
        "pull double pull double pull",
    );
    // The filter meets the end while it looks for an item to accept.
    collects(
        "Iter.collect(Iter.filter(Range(at: 4u64 end: 7u64) fourth))",
        &[4],
        "pull fourth pull fourth pull fourth pull",
    );
    collects(
        "Iter.collect(Iter.skip(Range(at: 0u64 end: 2u64) 5u64))",
        &[],
        "pull pull pull",
    );
    collects(
        "Iter.collect(Iter.skip(Range(at: 0u64 end: 2u64) 0u64))",
        &[0, 1],
        "pull pull pull",
    );
    collects(
        "Iter.collect(Iter.filter(Iter.map(Range(at: 3u64 end: 3u64) double) fourth))",
        &[],
        "pull",
    );
}

/// Two consumers of one adapter share no state: `take` and `skip` split what
/// it gives, and each asks the source for its own items.
#[test]
fn split_consumers_of_one_adapter_are_independent() {
    enters(
        "fn sample returns r: {(List U64) (List U64)} do
          let mapped be (Iter.map (Range at = 0u64 end = 4u64) double) endlet
          return {(Iter.collect (Iter.take mapped 2u64)) (Iter.collect (Iter.skip mapped 2u64))}
        endfn",
        Value::Tuple(vec![numbers(&[0, 2]), numbers(&[4, 6])]),
        "pull double pull double
         pull double pull double pull double pull double pull",
    );
}

/// A callback keeps what it captures, and an adapter its source, after the
/// function that made them returned; two consumers each read both, and the
/// run leaves neither live, which `agrees` checks.
#[test]
fn captures_and_the_source_live_as_long_as_an_adapter() {
    enters(
        "fn shifted takes {base: (List U64) names: (List Str)} returns r: (Iter Item = U64) do
          let more be (List.append base 1u64) endlet
          return (Iter.map
            (Iter.filter
              base
              lambda takes {n: U64} returns r: Bool do
                return (Equatable.equal (List.length names) 2u64)
              endlambda
            )
            lambda takes {n: U64} returns r: U64 do return (U64.add n (List.length more)) endlambda
          )
        endfn
        fn sample returns r: {(List U64) (List U64) (List U64)} do
          let held be (shifted [10u64 20u64] [\"a\" \"b\"]) endlet
          let (Option.some value = {_ rest}) be (Iter.next held) else return {[] [] []} endlet
          return {(Iter.collect rest) (Iter.collect held) (Iter.collect (shifted [30u64] [\"a\"]))}
        endfn",
        Value::Tuple(vec![numbers(&[23]), numbers(&[13, 23]), numbers(&[])]),
        "",
    );
}

/// The stepper with a record of the functions it enters, and of those on top
/// of the stack, past their entry, when a run stopped. From the entry
/// numbered `trap_at` of `slow` it answers a trap in place of the step.
struct Watch<'a> {
    program: &'a Program,
    code: Evaluator<'a>,
    entered: RefCell<Vec<&'a str>>,
    trap_at: Option<usize>,
}

impl<'a> Watch<'a> {
    fn new(program: &'a Program, trap_at: Option<usize>) -> Self {
        Self {
            program,
            code: Evaluator::new(program).unwrap(),
            entered: RefCell::default(),
            trap_at,
        }
    }

    fn top(&self, ctx: &mut Context<'_>) -> &'a str {
        let name = &self.program.functions[ctx.function().unwrap() as usize].name;
        name.strip_prefix("app.core.").unwrap_or(name)
    }

    /// The entries of the functions of [`MARKS`].
    fn marks(&self) -> Vec<&'a str> {
        let entered = self.entered.borrow();
        let marks = entered.iter().filter(|name| MARKS.contains(name));
        marks.copied().collect()
    }
}

impl Code for Watch<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.resume().unwrap() == 0 {
            let top = self.top(ctx);
            self.entered.borrow_mut().push(top);
            let calls = self.marks().iter().filter(|name| **name == "slow").count();
            if top == "slow" && self.trap_at == Some(calls) {
                let _ = ctx.trap(Trap::InvalidCheckedProgram, 0);
                return Step::Trap;
            }
        }
        self.code.step(ctx)
    }
}

/// `slow` calls `grow` before it answers, so that it is suspended below
/// another frame and is resumed; the list it holds doubles `size` times.
fn slowly(size: u64) -> Program {
    let source = format!(
        "{SOURCES}
        fn grow takes {{xs: List(U64) n: U64}} returns r: (List U64) do
          if (Equatable.equal n 0u64) then return xs
          else return (grow (List.concat xs xs) (U64.sub n 1u64)) endif
        endfn
        fn slow takes {{n: U64}} returns r: U64 do
          let length be (List.length (grow [n] {size}u64)) endlet
          return (U64.add n length)
        endfn
        fn sample returns r: (List U64) do
          return (Iter.collect (Iter.take (Iter.map (Naturals 0u64) slow) 3u64))
        endfn"
    );
    lower(&checked(&source).1).unwrap()
}

/// At a quota of one the run yields inside the callback, on its own frame,
/// and goes on where it stopped: no pull and no callback is entered again.
#[test]
fn a_yield_inside_a_callback_replays_nothing() {
    let program = slowly(2);
    let code = Watch::new(&program, None);
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, code.code.globals(), &mut host);
    code.code.start(&mut ctx).unwrap();
    let mut inside = 0;
    loop {
        match run(&mut ctx, &code, 1) {
            Outcome::Completed => break,
            Outcome::Yielded => {
                if code.top(&mut ctx) == "slow" && ctx.resume().unwrap() != 0 {
                    inside += 1;
                }
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(
        inside >= 3,
        "each of the three calls was suspended: {inside}"
    );
    assert_eq!(
        code.marks(),
        ["pull", "slow", "pull", "slow", "pull", "slow"]
    );
    crate::source::compare(&mut ctx, &numbers(&[4, 5, 6]));
    let result = ctx.result();
    ctx.store().drop_cell(result).unwrap();
    assert_eq!(ctx.live_size(), ctx.stats().type_bytes);
}

/// A callback that stops the run, here at its second call, is the last thing
/// the chain enters: no later item is pulled. Source has no failing `fn`, so
/// the trap, which is a toolchain's defect, is put in its place.
#[test]
fn a_trap_in_a_callback_ends_the_chain() {
    let program = slowly(2);
    for quota in [1, UNBOUNDED] {
        let code = Watch::new(&program, Some(2));
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.code.globals(), &mut host);
        code.code.start(&mut ctx).unwrap();
        let trap = loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Yielded => {}
                Outcome::Trapped(trap) => break trap.trap,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(trap, Trap::InvalidCheckedProgram);
        assert_eq!(code.marks(), ["pull", "slow", "pull", "slow"], "{quota}");
    }
}

/// Memory runs out inside the first callback: the chain asks for nothing
/// more, and the frames, the adapters and the source are all released.
#[test]
fn exhaustion_inside_a_callback_releases_the_chain() {
    const SMALL: u64 = 64 * 1024;
    let program = slowly(20);
    for quota in [1, UNBOUNDED] {
        let code = Watch::new(&program, None);
        let mut host = Refusing;
        let mut ctx = Context::new(SMALL, code.code.globals(), &mut host);
        code.code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Yielded => {}
                Outcome::MemoryExhausted => break,
                other => panic!("{other:?}"),
            }
        }
        // `grow` alone calls it, and the callback alone calls `grow`.
        assert_eq!(code.top(&mut ctx), "std.builtin.List.concat", "{quota}");
        assert_eq!(code.marks(), ["pull", "slow"], "{quota}");

        // The same run as a root, which releases the frames it stops in.
        let mut ctx = Context::new(SMALL, code.code.globals(), &mut host);
        let ended = code.code.root(quota).unwrap().enter_in(&mut ctx);
        assert!(matches!(ended, Rooted::MemoryExhausted), "{ended:?}");
        assert_eq!(ctx.live_size(), ctx.stats().type_bytes, "{quota}");
    }
}
