//! The programs of the matrix of `docs/spec/06-runtime.md`, "Tail calls":
//! each position of its table and each kind of callee. The tests of
//! `vibra-lower` step them, those of `vibra-build` run them as linked
//! processes, and those of `vibra-conformance` give the interpreter's depth.
//!
//! Every program counts its `DEPTH` hops and gives that number. Each is
//! written once for a call of a `fn` and once for an `await` of a `proc`:
//! `KIND` is the keyword, `CALLABLE` the callable type, `HOP` a call of `hop`,
//! `NEXT` that call one hop further, and `RUN` what stands before a call.
//! `ROW` is the ceiling of a procedure that awaits a member of `Spin`, and
//! `SPUN` that row in a callable type.

/// `source` for the calls of functions or, with `awaits`, for the awaits of
/// procedures.
fn written(source: &str, awaits: bool) -> String {
    let (kind, callable, run) = if awaits {
        ("proc", "Proc", "await ")
    } else {
        ("fn", "Fn", "")
    };
    source
        .replace("RUN ", run)
        .replace("NEXT", "HOP(I32.sub(n 1i32) I32.add(acc 1i32))")
        .replace("HOP", &format!("{run}hop"))
        .replace("KIND", kind)
        .replace("CALLABLE", callable)
}

/// One member that counts its hops.
const SPIN: &str = "interface Spin
    KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 endKIND
    endinterface";

const HELPERS: &str = "
fn pred takes {n: I32} returns r: (Option I32) do
  if (Equatable.equal n 0i32) then return (Option.none)
  else return (Option.some value = (I32.sub n 1i32)) endif endfn
KIND sample returns r: I32 ROW do return HOP(DEPTH 0i32) endKIND
";

/// The rows of the table that are tail positions, as the body of `hop`.
pub(super) const TAIL_POSITIONS: [(&str, &str); 9] = [
    (
        "the operand of return",
        "if Equatable.equal(n 0i32) then return acc else return NEXT endif",
    ),
    (
        "the final value of a do",
        "if Equatable.equal(n 0i32) then return acc
         else return do let m be I32.sub(n 1i32) endlet HOP(m I32.add(acc 1i32)) enddo endif",
    ),
    (
        "the else of an if",
        "return if Equatable.equal(n 0i32) then acc else NEXT endif",
    ),
    (
        "the then of an if",
        "return if Bool.not(Equatable.equal(n 0i32)) then NEXT else acc endif",
    ),
    (
        "both branches of an if",
        "if Equatable.equal(n 0i32) then return acc else
         return if Equatable.equal(I32.add(n acc) n) then NEXT else NEXT endif endif",
    ),
    (
        "an arm of a match",
        "return match pred(n)
           case Option.none() acc
           case Option.some(value: m) HOP(m I32.add(acc 1i32))
         endmatch",
    ),
    (
        "the one arm of a match",
        "if Equatable.equal(n 0i32) then return acc else
         return match {n acc} case {m a} HOP(I32.sub(m 1i32) I32.add(a 1i32)) endmatch endif",
    ),
    (
        "a do in an arm in a branch",
        "return if Equatable.equal(n 0i32) then acc else
           match pred(n)
             case Option.some(value: m) do let a be I32.add(acc 1i32) endlet HOP(m a) enddo
             case Option.none() acc
           endmatch endif",
    ),
    (
        "a return in the fallback of a let",
        "let Option.none() be pred(n) else return NEXT endlet return acc",
    ),
];

pub(super) fn positioned(body: &str, guard: &str, awaits: bool) -> String {
    written(
        &format!(
            "{HELPERS} KIND hop takes {{n: I32 acc: I32}} returns r: I32 {guard} do {body} endKIND"
        )
        .replace("ROW", ""),
        awaits,
    )
}

/// Declarations a callee kind uses, then the body of `hop` whose last hop
/// goes through it.
pub(super) const CALLEES: [(&str, &str); 16] = [
    (
        "a function held in a field",
        "type Table of {step: (CALLABLE {Table I32 I32} I32)} endtype
         KIND go takes {t: Table n: I32 acc: I32} returns r: I32 do
           return if Equatable.equal(n 0i32) then acc
             else RUN t.step(t I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do return RUN go(Table(step: go) n acc) endKIND",
    ),
    (
        "a function held in a list",
        "type Table of (List (CALLABLE {Table I32 I32} I32)) endtype
         KIND go takes {t: Table n: I32 acc: I32} returns r: I32 do
           let Table(steps) be t endlet
           let Option.some(value: step) be steps(1u64) else return 0i32 endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN step(t I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do return RUN go(Table([go go]) n acc) endKIND",
    ),
    (
        "a function held in a dict",
        "type Table of (Dict I32 (CALLABLE {Table I32 I32} I32)) endtype
         KIND go takes {t: Table n: I32 acc: I32} returns r: I32 do
           let Table(steps) be t endlet
           let Option.some(value: step) be steps(7i32) else return 0i32 endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN step(t I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do return RUN go(Table([7i32: go]) n acc) endKIND",
    ),
    (
        "a function held in a dict of texts",
        "type Table of (Dict Str (CALLABLE {Table I32 I32} I32)) endtype
         KIND go takes {t: Table n: I32 acc: I32} returns r: I32 do
           let Table(steps) be t endlet
           let Option.some(value: step) be steps(\"b\") else return 0i32 endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN step(t I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do
           return RUN go(Table([\"a\": go \"b\": go]) n acc) endKIND",
    ),
    (
        "a walk over Iter.next",
        "type Countdown of I32 impl Iter
           type Item of I32 endtype
           fn next takes {value: Self} returns step: (Option {Item Self}) do
             let (Countdown n) be value endlet
             return if (Equatable.equal n 0i32) then (Option.none)
               else (Option.some value = {n (Countdown (I32.sub n 1i32))}) endif endfn
         endimpl endtype
         KIND walk(T) takes {items: T acc: I32} returns r: I32 given {T: Iter} do
           let Option.some(value: {_ rest}) be Iter.next(items) else return acc endlet
           return RUN walk(rest I32.add(acc 1i32)) endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do return RUN walk(Countdown(n) acc) endKIND",
    ),
    (
        "a parameter",
        "KIND relay takes {f: CALLABLE({I32 I32} I32) n: I32 acc: I32} returns r: I32 do
           return RUN f(n acc) endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do
           return if Equatable.equal(n 0i32) then acc
             else RUN relay(hop I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND",
    ),
    (
        "a captured function in an anonymous one",
        "KIND hop takes {n: I32 acc: I32} returns r: I32 do
           let next: CALLABLE({I32 I32} I32) be hop endlet
           let step be KIND takes {m: I32 a: I32} returns r: I32 do return RUN next(m a) endKIND endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN step(I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND",
    ),
    (
        "a member dispatched statically",
        "SPIN type Loop of I32 impl Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             return if Equatable.equal(n 0i32) then acc
               else RUN Spin.spin(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do return RUN Spin.spin(Loop(1i32) n acc) endKIND",
    ),
    (
        "a member selected by a bound",
        "SPIN type Loop of I32 impl Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             return RUN go(value n acc) endKIND
         endimpl endtype
         KIND go(T) takes {value: T n: I32 acc: I32} returns r: I32 ROW given {T: Spin} do
           return if Equatable.equal(n 0i32) then acc
             else RUN Spin.spin(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do return RUN go(Loop(1i32) n acc) endKIND",
    ),
    (
        "a default member",
        "interface Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             return if Equatable.equal(n 0i32) then acc
               else RUN Spin.spin(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         endinterface
         type Loop of I32 impl Spin endimpl endtype
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do return RUN Spin.spin(Loop(1i32) n acc) endKIND",
    ),
    (
        "a member of an interface value",
        "SPIN type Loop of I32 impl Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             let held: Spin be value endlet
             return if Equatable.equal(n 0i32) then acc
               else RUN Spin.spin(held I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do
           let held: Spin be Loop(1i32) endlet return RUN Spin.spin(held n acc) endKIND",
    ),
    (
        "a member as a value",
        "SPIN type Loop of I32 impl Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             let next: CALLABLE({Loop I32 I32} I32 SPUN) be Spin.spin endlet
             return if Equatable.equal(n 0i32) then acc
               else RUN next(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do return RUN Spin.spin(Loop(1i32) n acc) endKIND",
    ),
    (
        "a member of a bound as a value",
        "SPIN type Loop of I32 impl Spin
           KIND spin takes {value: Self n: I32 acc: I32} returns r: I32 do
             return RUN go(value n acc) endKIND
         endimpl endtype
         KIND go(T) takes {value: T n: I32 acc: I32} returns r: I32 ROW given {T: Spin} do
           let next: CALLABLE({T I32 I32} I32 SPUN) be Spin.spin endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN next(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 ROW do return RUN go(Loop(1i32) n acc) endKIND",
    ),
    (
        "a generic function as a value",
        "type Table(T) of {step: (CALLABLE {(Table T) T I32 I32} I32)} endtype
         KIND go(T) takes {t: Table(T) x: T n: I32 acc: I32} returns r: I32 do
           let _ be [x] endlet
           return if Equatable.equal(n 0i32) then acc
             else RUN t.step(t x I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         KIND hop takes {n: I32 acc: I32} returns r: I32 do
           let t: Table(Str) be Table(step: go) endlet return RUN go(t \"a\" n acc) endKIND",
    ),
    (
        "a member under a proved bare ensures",
        "KIND hop takes {n: I32 acc: I32} returns r: I32 ensures true do
           return if Equatable.equal(n 0i32) then acc else NEXT endif endKIND",
    ),
    (
        "a callee under a requires with else",
        "fn some takes {n: I32} returns b: Bool do return (Bool.not (Equatable.equal n 0i32)) endfn
         KIND hop takes {n: I32 acc: I32} returns r: I32 requires some(n) else acc do
           return NEXT endKIND",
    ),
];

/// The program of the callee kind `body`.
pub(super) fn dispatched(body: &str, awaits: bool) -> String {
    let source = format!("{HELPERS}{}", body.replace("SPIN", SPIN));
    let spins = awaits && source.contains("interface Spin");
    let (row, spun) = if spins {
        ("performs {Spin}", "{Spin}")
    } else {
        ("", "")
    };
    written(&source.replace("ROW", row).replace("SPUN", spun), awaits)
}

/// The places of the table that are no tail position, as the declarations
/// before `hop`, its guard, and its body: work remains after the call.
pub(super) const OTHER_POSITIONS: [(&str, &str, &str); 7] = [
    (
        "the initializer of a let",
        "",
        "if Equatable.equal(n 0i32) then return acc else let r2 be NEXT endlet return r2 endif",
    ),
    (
        "an operand",
        "",
        "if Equatable.equal(n 0i32) then return acc else return I32.add(NEXT 0i32) endif",
    ),
    (
        "a condition",
        "",
        "if Equatable.equal(n 0i32) then return acc else
         return if Equatable.equal(NEXT DEPTH) then DEPTH else 0i32 endif endif",
    ),
    (
        "the subject of a match",
        "",
        "if Equatable.equal(n 0i32) then return acc else
         return match NEXT case 0i32 0i32 case r2 r2 endmatch endif",
    ),
    (
        "the value a fallback tests",
        "",
        "if Equatable.equal(n 0i32) then return acc else
         let 0i32 be NEXT else return DEPTH endlet return 0i32 endif",
    ),
    (
        "under a pending ensures with else",
        "ensures Equatable.equal(r DEPTH) else 0i32",
        "if Equatable.equal(n 0i32) then return acc else return NEXT endif",
    ),
    (
        "at the end of an arm under a pending ensures with else",
        "ensures Equatable.equal(r DEPTH) else 0i32",
        "return match pred(n)
           case Option.none() acc
           case Option.some(value: m) HOP(m I32.add(acc 1i32))
         endmatch",
    ),
];

/// The operand of `try`: the carrier is inspected after the call.
pub(super) fn tried(awaits: bool) -> String {
    written(
        "KIND step takes {n: I32 acc: I32} returns r: Option(I32) do
           if Equatable.equal(n 0i32) then return Option.some(value: acc)
           else return Option.some(value: try RUN step(I32.sub(n 1i32) I32.add(acc 1i32))) endif
         endKIND
         KIND sample returns r: I32 do
           let Option.some(value: x) be RUN step(DEPTH 0i32) else return 0i32 endlet
           return x endKIND",
        awaits,
    )
}

/// `last` ends in a call of a member that hops through itself. The result of
/// `count` is passed on, that of `same` is reboxed, and that of `made`, a
/// member dispatched statically, is widened: each leaves the same `Loop`.
pub(super) fn after(last: &str, awaits: bool) -> String {
    written(
        &"interface Walk
           fn size takes {value: Self} returns r: I32 endfn
           KIND count takes {value: Self n: I32 acc: I32} returns r: Loop endKIND
           KIND same takes {value: Self n: I32 acc: I32} returns r: Self endKIND
         endinterface
         type Loop of I32 impl Walk
           fn size takes {value: Self} returns r: I32 do let (Loop x) be value endlet return x endfn
           KIND count takes {value: Self n: I32 acc: I32} returns r: Loop do
             return if Equatable.equal(n 0i32) then Loop(acc)
               else RUN Walk.count(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
           KIND same takes {value: Self n: I32 acc: I32} returns r: Self do
             return if Equatable.equal(n 0i32) then Loop(acc)
               else RUN Walk.same(value I32.sub(n 1i32) I32.add(acc 1i32)) endif endKIND
         endimpl endtype
         LAST
         KIND sample returns r: I32 ROW do
           let held: Walk be Loop(1i32) endlet
           return Walk.size(RUN last(held Loop(1i32))) endKIND"
            .replace("LAST", last)
            .replace("ROW", if awaits { "performs {Walk}" } else { "" }),
        awaits,
    )
}

/// The endings [`after`] compares, each with whether work remains after the
/// member returns.
pub(super) const ENDINGS: [(&str, bool, &str); 4] = [
    (
        "passed on",
        false,
        "KIND last takes {held: Walk loop: Loop} returns r: Loop ROW do
           return RUN Walk.count(held DEPTH 0i32) endKIND",
    ),
    (
        "reboxed",
        true,
        "KIND last takes {held: Walk loop: Loop} returns r: Walk ROW do
           return RUN Walk.same(held DEPTH 0i32) endKIND",
    ),
    (
        "static, not widened",
        false,
        "KIND last takes {held: Walk loop: Loop} returns r: Loop ROW do
           return RUN Walk.same(loop DEPTH 0i32) endKIND",
    ),
    (
        "widened",
        true,
        "KIND last takes {held: Walk loop: Loop} returns r: Walk ROW do
           return RUN Walk.same(loop DEPTH 0i32) endKIND",
    ),
];
