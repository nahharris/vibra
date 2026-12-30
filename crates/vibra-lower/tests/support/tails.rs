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
        .replace("NEXT", "RUN (hop (I32.sub n 1i32) (I32.add acc 1i32))")
        .replace("RUN ", run)
        .replace("LAMBDA", if awaits { "procLambda" } else { "lambda" })
        .replace("KIND", kind)
        .replace("CALLABLE", callable)
}

/// One member that counts its hops.
const SPIN: &str = "interface Spin do
    KIND spin {value: Self n: I32 acc: I32} r: I32
    endinterface";

const HELPERS: &str = "
fn pred {n: I32} r: (Option I32) do
  if (Equatable.equal n 0i32) do return (Option.none)
  else return (Option.some value = (I32.sub n 1i32)) endif endfn
KIND sample {} r: I32 ROW do return RUN (hop DEPTH 0i32) endKIND
";

/// The rows of the table that are tail positions, as the body of `hop`.
pub(super) const TAIL_POSITIONS: [(&str, &str); 9] = [
    (
        "the operand of return",
        "if (Equatable.equal n 0i32) do return acc else return NEXT endif",
    ),
    (
        "the final value of a do",
        "if (Equatable.equal n 0i32) do return acc
         else return block let m = (I32.sub n 1i32) RUN (hop m (I32.add acc 1i32)) endblock endif",
    ),
    (
        "the else of an if",
        "return if (Equatable.equal n 0i32) do acc else NEXT endif",
    ),
    (
        "the do of an if",
        "return if (Bool.not (Equatable.equal n 0i32)) do NEXT else acc endif",
    ),
    (
        "both branches of an if",
        "if (Equatable.equal n 0i32) do return acc else
         return if (Equatable.equal (I32.add n acc) n) do NEXT else NEXT endif endif",
    ),
    (
        "an arm of a match",
        "return match (pred n)
           case (Option.none) do acc endcase
           case (Option.some value = m) do RUN (hop m (I32.add acc 1i32)) endcase
         endmatch",
    ),
    (
        "the one arm of a match",
        "if (Equatable.equal n 0i32) do return acc else
         return match {n acc} case {m a} do RUN (hop (I32.sub m 1i32) (I32.add a 1i32)) endcase endmatch endif",
    ),
    (
        "a do in an arm in a branch",
        "return if (Equatable.equal n 0i32) do acc else
           match (pred n)
             case (Option.some value = m) do block let a = (I32.add acc 1i32) RUN (hop m a) endblock endcase
             case (Option.none) do acc endcase
           endmatch endif",
    ),
    (
        "a return in the fallback of a let",
        "let (Option.none) = (pred n) otherwise return NEXT endlet return acc",
    ),
];

pub(super) fn positioned(body: &str, guard: &str, awaits: bool) -> String {
    written(
        &format!(
            "{HELPERS} KIND hop {{n: I32 acc: I32}} r: I32 {guard} do {body} endKIND"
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
        "type Table = {step: (CALLABLE {Table I32 I32} I32)}
         KIND go {t: Table n: I32 acc: I32} r: I32 do
           return if (Equatable.equal n 0i32) do acc
             else RUN (t.step t (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 do return RUN (go (Table step = go) n acc) endKIND",
    ),
    (
        "a function held in a list",
        "type Table = (List (CALLABLE {Table I32 I32} I32))
         KIND go {t: Table n: I32 acc: I32} r: I32 do
           let (Table steps) = t
           let (Option.some value = step) = (steps 1u64) otherwise return 0i32 endlet
           return if (Equatable.equal n 0i32) do acc
             else RUN (step t (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 do return RUN (go (Table [go go]) n acc) endKIND",
    ),
    (
        "a function held in a dict",
        "type Table = (Dict I32 (CALLABLE {Table I32 I32} I32))
         KIND go {t: Table n: I32 acc: I32} r: I32 do
           let (Table steps) = t
           let (Option.some value = step) = (steps 7i32) otherwise return 0i32 endlet
           return if (Equatable.equal n 0i32) do acc
             else RUN (step t (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 do return RUN (go (Table [7i32 = go]) n acc) endKIND",
    ),
    (
        "a function held in a dict of texts",
        "type Table = (Dict Str (CALLABLE {Table I32 I32} I32))
         KIND go {t: Table n: I32 acc: I32} r: I32 do
           let (Table steps) = t
           let (Option.some value = step) = (steps \"b\") otherwise return 0i32 endlet
           return if (Equatable.equal n 0i32) do acc
             else RUN (step t (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 do
           return RUN (go (Table [\"a\" = go \"b\" = go]) n acc) endKIND",
    ),
    (
        "a walk over Iter.next",
        "type Countdown = I32 do impl Iter do
           type Item = I32
           fn next {value: Self} step: (Option {Item Self}) do
             let (Countdown n) = value
             return if (Equatable.equal n 0i32) do (Option.none)
               else (Option.some value = {n (Countdown (I32.sub n 1i32))}) endif endfn
         endimpl endtype
         KIND walk {items: T acc: I32} r: I32 generic {T} where T: Iter do
           let (Option.some value = {_ rest}) = (Iter.next items) otherwise return acc endlet
           return RUN (walk rest (I32.add acc 1i32)) endKIND
         KIND hop {n: I32 acc: I32} r: I32 do return RUN (walk (Countdown n) acc) endKIND",
    ),
    (
        "a parameter",
        "KIND relay {f: (CALLABLE {I32 I32} I32) n: I32 acc: I32} r: I32 do
           return RUN (f n acc) endKIND
         KIND hop {n: I32 acc: I32} r: I32 do
           return if (Equatable.equal n 0i32) do acc
             else RUN (relay hop (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND",
    ),
    (
        "a captured function in an anonymous one",
        "KIND hop {n: I32 acc: I32} r: I32 do
           let next: (CALLABLE {I32 I32} I32) = hop
           let step = LAMBDA {m: I32 a: I32} r: I32 do return RUN (next m a) endLAMBDA
           return if (Equatable.equal n 0i32) do acc
             else RUN (step (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND",
    ),
    (
        "a member dispatched statically",
        "SPIN type Loop = I32 do impl Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             return if (Equatable.equal n 0i32) do acc
               else RUN (Spin.spin value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop {n: I32 acc: I32} r: I32 ROW do return RUN (Spin.spin (Loop 1i32) n acc) endKIND",
    ),
    (
        "a member selected by a bound",
        "SPIN type Loop = I32 do impl Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             return RUN (go value n acc) endKIND
         endimpl endtype
         KIND go {value: T n: I32 acc: I32} r: I32 generic {T} where T: Spin ROW do
           return if (Equatable.equal n 0i32) do acc
             else RUN (Spin.spin value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 ROW do return RUN (go (Loop 1i32) n acc) endKIND",
    ),
    (
        "a default member",
        "interface Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             return if (Equatable.equal n 0i32) do acc
               else RUN (Spin.spin value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         endinterface
         type Loop = I32 do impl Spin do endimpl endtype
         KIND hop {n: I32 acc: I32} r: I32 ROW do return RUN (Spin.spin (Loop 1i32) n acc) endKIND",
    ),
    (
        "a member of an interface value",
        "SPIN type Loop = I32 do impl Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             let held: Spin = value
             return if (Equatable.equal n 0i32) do acc
               else RUN (Spin.spin held (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop {n: I32 acc: I32} r: I32 ROW do
           let held: Spin = (Loop 1i32) return RUN (Spin.spin held n acc) endKIND",
    ),
    (
        "a member as a value",
        "SPIN type Loop = I32 do impl Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             let next: (CALLABLE {Loop I32 I32} I32 SPUN) = Spin.spin
             return if (Equatable.equal n 0i32) do acc
               else RUN (next value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         endimpl endtype
         KIND hop {n: I32 acc: I32} r: I32 ROW do return RUN (Spin.spin (Loop 1i32) n acc) endKIND",
    ),
    (
        "a member of a bound as a value",
        "SPIN type Loop = I32 do impl Spin do
           KIND spin {value: Self n: I32 acc: I32} r: I32 do
             return RUN (go value n acc) endKIND
         endimpl endtype
         KIND go {value: T n: I32 acc: I32} r: I32 generic {T} where T: Spin ROW do
           let next: (CALLABLE {T I32 I32} I32 SPUN) = Spin.spin
           return if (Equatable.equal n 0i32) do acc
             else RUN (next value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 ROW do return RUN (go (Loop 1i32) n acc) endKIND",
    ),
    (
        "a generic function as a value",
        "type Table = {step: (CALLABLE {(Table T) T I32 I32} I32)} generic {T} endtype
         KIND go {t: (Table T) x: T n: I32 acc: I32} r: I32 generic {T} do
           let _ = [x]
           return if (Equatable.equal n 0i32) do acc
             else RUN (t.step t x (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         KIND hop {n: I32 acc: I32} r: I32 do
           let t: (Table Str) = (Table step = go) return RUN (go t \"a\" n acc) endKIND",
    ),
    (
        "a member under a proved bare ensures",
        "KIND hop {n: I32 acc: I32} r: I32 ensures true do
           return if (Equatable.equal n 0i32) do acc else NEXT endif endKIND",
    ),
    (
        "a callee under a requires with else",
        "fn some {n: I32} b: Bool do return (Bool.not (Equatable.equal n 0i32)) endfn
         KIND hop {n: I32 acc: I32} r: I32 requires (some n) else acc endrequires do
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
        "if (Equatable.equal n 0i32) do return acc else let r2 = NEXT return r2 endif",
    ),
    (
        "an operand",
        "",
        "if (Equatable.equal n 0i32) do return acc else return (I32.add NEXT 0i32) endif",
    ),
    (
        "a condition",
        "",
        "if (Equatable.equal n 0i32) do return acc else
         return if (Equatable.equal NEXT DEPTH) do DEPTH else 0i32 endif endif",
    ),
    (
        "the subject of a match",
        "",
        "if (Equatable.equal n 0i32) do return acc else
         return match NEXT case 0i32 do 0i32 endcase case r2 do r2 endcase endmatch endif",
    ),
    (
        "the value a fallback tests",
        "",
        "if (Equatable.equal n 0i32) do return acc else
         let 0i32 = NEXT otherwise return DEPTH endlet return 0i32 endif",
    ),
    (
        "under a pending ensures with else",
        "ensures (Equatable.equal r DEPTH) else 0i32 endensures",
        "if (Equatable.equal n 0i32) do return acc else return NEXT endif",
    ),
    (
        "at the end of an arm under a pending ensures with else",
        "ensures (Equatable.equal r DEPTH) else 0i32 endensures",
        "return match (pred n)
           case (Option.none) do acc endcase
           case (Option.some value = m) do RUN (hop m (I32.add acc 1i32)) endcase
         endmatch",
    ),
];

/// The operand of `try`: the carrier is inspected after the call.
pub(super) fn tried(awaits: bool) -> String {
    written(
        "KIND step {n: I32 acc: I32} r: (Option I32) do
           if (Equatable.equal n 0i32) do return (Option.some value = acc)
           else return (Option.some value = try RUN (step (I32.sub n 1i32) (I32.add acc 1i32))) endif
         endKIND
         KIND sample {} r: I32 do
           let (Option.some value = x) = RUN (step DEPTH 0i32) otherwise return 0i32 endlet
           return x endKIND",
        awaits,
    )
}

/// `last` ends in a call of a member that hops through itself. The result of
/// `count` is passed on, that of `same` is reboxed, and that of `made`, a
/// member dispatched statically, is widened: each leaves the same `Loop`.
pub(super) fn after(last: &str, awaits: bool) -> String {
    written(
        &"interface Walk do
           fn size {value: Self} r: I32
           KIND count {value: Self n: I32 acc: I32} r: Loop
           KIND same {value: Self n: I32 acc: I32} r: Self
         endinterface
         type Loop = I32 do impl Walk do
           fn size {value: Self} r: I32 do let (Loop x) = value return x endfn
           KIND count {value: Self n: I32 acc: I32} r: Loop do
             return if (Equatable.equal n 0i32) do (Loop acc)
               else RUN (Walk.count value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
           KIND same {value: Self n: I32 acc: I32} r: Self do
             return if (Equatable.equal n 0i32) do (Loop acc)
               else RUN (Walk.same value (I32.sub n 1i32) (I32.add acc 1i32)) endif endKIND
         endimpl endtype
         LAST
         KIND sample {} r: I32 ROW do
           let held: Walk = (Loop 1i32)
           return (Walk.size RUN (last held (Loop 1i32))) endKIND"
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
        "KIND last {held: Walk loop: Loop} r: Loop ROW do
           return RUN (Walk.count held DEPTH 0i32) endKIND",
    ),
    (
        "reboxed",
        true,
        "KIND last {held: Walk loop: Loop} r: Walk ROW do
           return RUN (Walk.same held DEPTH 0i32) endKIND",
    ),
    (
        "static, not widened",
        false,
        "KIND last {held: Walk loop: Loop} r: Loop ROW do
           return RUN (Walk.same loop DEPTH 0i32) endKIND",
    ),
    (
        "widened",
        true,
        "KIND last {held: Walk loop: Loop} r: Walk ROW do
           return RUN (Walk.same loop DEPTH 0i32) endKIND",
    ),
];
