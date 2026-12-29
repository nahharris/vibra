# Vibra and VIBON syntax draft

**Approved design, 2026-12-29.** This draft incorporates the owner's
[first](../contracts.md#round-1-decisions) and [second](../contracts.md#round-2-decisions)
rounds of decisions and the [keyword study](keywords/README.md).
The [charter](../../../spec/00-charter.md) and [source chapter](../../../spec/01-source-language.md)
still govern the compiler. See [semantic checks](README.md#semantic-checks)
for executable examples written in the current syntax.

## Accepted direction

| Decision | Example | Consequence |
| --- | --- | --- |
| S1 · Prefix application | `(I32.mul x y)`, `(List T)`, `(Celsius x)` | Values, types and constructor patterns put the head first. Arithmetic uses named calls. |
| S2 · Types and values | `{size: I32}`, `{size = 2i32}`, `["a" = 1i32]`, `[=]` | Value syntax changes in source and VIBON together. Requalify canonical bytes. |
| S2.1 · Type bindings | `where T: Ordered`, `type Item = U8`, `(Iter Item = U8)` | A colon gives a bound on a type. An equals sign supplies a type. |
| S3 · Branch ownership | `if p do a elseif q do b else c endif`, `otherwise … endlet` | A used conditional requires `else`. A binding fallback has its own keyword. |
| S4 · Anonymous callables | `lambda … endlambda`, `procLambda … endprocLambda` | Each opener identifies one callable kind without inspecting its effect row. |

The owner also settled three rules in round 2.

- **S5** uses one parameter vector. Required positional arguments come
  before defaulted labels, both in declarations and at calls. Pass a list
  for a variable number of runtime values.
- **S6.1** allows at most one interface bound per type parameter.
- **S7.1** accepts `when` with a certified Bool guard. False continues
  matching. A guarded arm cannot prove coverage.

The [keyword decisions](../contracts.md#keyword-decisions) select `where`
for generic bounds, `invariant` for construction predicates and `let`
for local and module bindings. The [member review](#interface-members)
keeps `type` and `let` for associated declarations and omits `abstract`.
See the [enum proposal](enums.md) for named and
anonymous alternatives. See the [final owner decisions](../contracts.md#final-syntax-decisions).

## A page to teach from

Read the first word to know what follows. A keyword selects a built-in
form. An opening parenthesis starts an application. A bare function
name passes the function itself. In a binding, `:` states the requirement
and `=` supplies the definition. For a value these are its type and value.
For a type these are its bound and the type supplied. In a pattern `=`
introduces the subpattern for a named slot.

Supply required inputs by position. Override a default by writing its
label and `=`. In `samples`, `(adjust 8i32)` uses the default, and
`(adjust 8i32 scale = 5i32)` supplies a new scale.

```text
fn adjust {n: I32 scale: I32 = 3i32} r: I32
  do
    return (I32.mul (I32.sub n 2i32) scale)
endfn

fn samples {} pair: {I32 I32}
  do
    let base = (adjust 8i32)
    let high = (adjust 8i32 scale = 5i32)
    return {base high}
endfn

fn transform {x: I32 f: (Fn {I32} I32)} result: I32
  do
    return (f x)
endfn

fn firstAdjusted {items: (List I32)} result: I32
  do
    let (Option.some value = head) = (items 0u64) otherwise
      return 0i32
    endlet
    return (transform head lambda {u: I32} z: I32 do return (adjust u) endlambda)
endfn
```

`(samples)` returns `{18i32 30i32}`. An empty list takes the fallback in
`firstAdjusted`. With `[8i32]` it passes the first element and a function
value to `transform`, which calls the function once and returns `18i32`.
Parenthesizing that lambda alone would attempt a call with its input missing.

```text
fn label {hot: Bool warm: Bool} text: Str
  do
    return if hot do "hot" elseif warm do "warm" else "cold" endif
endfn

fn prepare {} plan: (Intent Void {})
  do
    let idle = procLambda {} result: Void do return void endprocLambda
    return (idle)
endfn
```

If both flags are true, `label` returns `"hot"`. The pure function `prepare`
builds a plan. Running that plan requires `await` in an authorized body.

The next example is a separate module. The caller supplies the input grant.

```text
use @std.io.IoError
use @std.io.StdinText as Reader enduse

proc readSize {source: Reader enabled: Bool} outcome: (Result U64 IoError)
  performs {Reader}
  do
    if enabled do
      let text = try await (Reader.read source 4096u64)
      return (Result.ok value = (Str.length text))
    endif
    return (Result.ok value = 0u64)
endproc
```

The discarded `if` needs no `else`. When enabled, `await` yields
`(Result Str IoError)`. `try` propagates the same error or yields a `Str`.
The success path wraps the scalar count in the declared result type.
When disabled, the procedure returns zero without reading.

## One rule per position

The table gives fragments. Type variables stand for types in scope and
value names for inputs of the indicated types. In particular, `a` and `b`
are I32 values, `v` and `w` share a type, and `Celsius` is a wrapper
declared by `type Celsius = I32`. In the constructor row `x` is
an I32 value or a fresh pattern binder, depending on the position.

| Position | Candidate | Boundary |
| --- | --- | --- |
| Typed binding | `let x: T = v` | Local type may be inferred. A module binding requires one name, a type and a pure initializer. |
| Record type and value | `{x: I32 y: I32}` and `{x = a y = b}` | All entries have the same shape. No defaults in types or annotations in values. |
| Parameter | `n: I32` or `scale: I32 = 3i32` | Required irrefutable patterns first. Defaults only on names, constant, independent of parameters. |
| Argument | `(adjust 8i32 scale = 5i32)` | Positional first, then unique labels. Defaults belong to the selected callable. Never reorder effectful arguments to migrate old interleaving. |
| Constructor and pattern | `(Option.some value = x)`, `(Option.none)` | Keep named fields, including single-field cases. A wrapper like `(Celsius x)` stays positional. A pattern binds, a value constructs. |
| Record pattern | `{name = n}` | Match fields by name. Preserve omissions, coverage and shadowing rules. |
| Tuple, list, dictionary | `{a b}`, `[a b]`, `["k" = v "k2" = w]` | The first complete item followed by `=` selects a dictionary. Mixed entries fail. Keys can be complete expressions in source. |
| Empty shapes | `{}`, `[]`, `[=]` | Empty tuple, list and dictionary respectively. Supply an expected type such as `(List I32)` or `(Dict Str I32)` for an empty collection. No empty record spelling. |
| Type application | `(List T)`, `(Result (List T) E)`, `(Iter Item = U8)` | Ordinary type arguments are positional. An associated choice supplies an exact type. Keep implementation heads positional. |
| Callable types | `(Fn {I32 scale: I32} I32)`, `(Proc {Str} (Result Void IoError) {StdoutText})`, `(Intent T {StdinText})` | Required inputs are types, optional ones have names. No default values in the type. Preserve row position and omitted-row diagnostics. |

In value position `(Option.none)` needs an expected type such as
`(Option I32)`. A pattern gets this from its subject. The callable types
assume imports of `@std.io.IoError`, `@std.io.StdoutText` and `@std.io.StdinText`.

An equals sign belongs to its enclosing production. `x = y` is never an
expression or a mutation. Equality remains a call. No punctuation is
inferred from indentation. A label has an identifier on its left in calls
and records. A dictionary key need not be an identifier. A type annotation
is meaningful only where a type is admitted. For independent call shapes, `(f a = b)` has one
labelled argument and `(f a b)` has two positional arguments. S5 rejects
`(f a = b c)` because a positional follows a label. Constructor fields can be
mandatory labels even though ordinary callable labels have defaults.

For this example, assume `first` and `second` have type `(Fn {} I32)` and
`f` has type `(Fn {I32 k: I32} I32)`. Today their call can interleave
labelled and positional arguments. Rewriting
`f(k: first() second())` as `(f (second) k = (first))` would change
evaluation order. For a known function `f`, preserve the original order
by binding `let kValue = (first)` before `(f (second) k = kValue)`.
If the callee is computed, bind it before either argument. A formatter
must never make this transformation.

### Type bindings

A type parameter names a type to be supplied. A bound limits the choices.
An assignment supplies one. These are independent fragments in their
indicated scopes.

| Position | Value | Type |
| --- | --- | --- |
| Requirement | `let width: U64` in an interface | `where T: Ordered` on a generic |
| Definition | `let width: U64 = 8u64` in an implementation | `type Item = U8` in an implementation |
| Named argument | `(adjust 8i32 scale = 5i32)` | `(Iter Item = U8)` |

`where I: (Iter Item = T)` reads “I implements Iter with Item exactly T.”
Here `generic {T I}` introduces the two parameters. The bound on `I` and
the choice of `Item` have different roles. `(Iter Item: T)` would confuse
the choice with a bound. No bound is declared on `Item` itself.

With `I` inferred as `(List U8)`, its Iter implementation supplies U8 for
T. A value annotated `(Iter Item = U8)` instead hides the concrete type.
It supports `Iter.next` but cannot itself satisfy the generic bound on I.
Keep the [interface value rules](../../../spec/02-type-system.md#interface-values).

```text
type Score = I32
type Pair = {left: T right: T} generic {T} endtype

fn scores {x: I32 y: I32} result: (Pair Score)
  do
    return (Pair left = (Score x) right = (Score y))
endfn
```

`Score` is a [distinct nominal type](../../../spec/02-type-system.md#declared-types).
Its definition supplies its representation. Passing a bare I32 where a
Score is expected still fails. `(Pair Score)` supplies Score positionally
for T. The two fields describe values, so `left: T` gives a field type
and `left = (Score x)` supplies a field value. The `generic` clause is
why `Pair` needs `endtype` and `Score` does not.

Keep [generic inference and restrictions](../../../spec/02-type-system.md#generics).
There are no transparent aliases, defaulted or named generic arguments,
explicit type arguments at a function call, or local
statements that reassign T. Use `type Item` for an associated placeholder.
The equal sign replaces `of` throughout type definitions. The
[transfer check](type-slots/README.md) tested the spelling independently
of these restrictions.

## Calls, operators and boundaries

```text
fn applyNext {next: (Fn {} I32) step: (Fn {I32} I32)} result: I32
  do
    let f = next
    return (step (f))
endfn

fn pick {up: Bool} op: (Fn {I32 I32} I32)
  do
    return if up do I32.add else I32.sub endif
endfn

fn shift {up: Bool x: I32} result: I32
  do
    return ((pick up) x 2i32)
endfn
```

`next` is a value, `(f)` calls it with no arguments, and `step` consumes
its result. `(shift false 5i32)` selects subtraction and returns `3i32`.
In `(I32.sub 5i32 -2i32)` the second operand is a signed literal, yielding
`7i32`. Given a record `hooks: {run: (Fn {I32} I32)}`, `(hooks.run 5i32)`
calls its field. By contrast, `(items 0u64)` in `firstAdjusted` is a list
lookup that returns `(Option I32)`.

Read a complete callee, then complete arguments up to `)`. Evaluate the
callee once, then written arguments once in source order. A field selection
binds to the complete form on its left. Nothing consumes a following `(`
as a postfix call. Without a separator rule, `(send f(x))` could silently pass two arguments,
`f` and `(x)`. Require a separator before a following application after a
word or closing delimiter, except the lexical atom-part syntax. Diagnose
`f(x)` at the boundary rather than silently changing arity. A correctly
spaced `f (x)` can still be two intentional forms. Do not guess intent,
parse by casing or use the type checker to choose a tree.

**Alternative considered and declined.** In card C, read the first expression inside `(`.
A binary operator next would require exactly one right operand and `)`.
Otherwise finish the call. `(f (a + b) c)` is a call, `((f a) + b)` is
addition, `(f a + b)` and `(a + b * c)` are errors and `(x)` is always a
call. This avoids grouping and precedence but adds a second parenthesized
production. More seriously, `(f -2)` calls f and `(f - 2)` would subtract.
A minus before digits already belongs to the numeric token. Arbitrary
operator insertion also needs decisions about numeric type selection,
checked division, wrapping, certification, dispatch, and origins. The
[study](study/README.md) found no gain for C. Keep `(I32.add x y)` and
`(Ordered.greater x 0i32)`, including inside predicates. No implicit
numeric promotion, new symbolic aliases, or grouped expressions.

## Built-in forms and closers

“Macro” here means a closed, language-defined syntax form. No expansion,
user-defined syntax or evaluation of data. Each opener has one grammar,
including which positions take a type, pattern, statement, expression, or
declaration. A clause belongs to its parent. Fixed operands are complete
forms. A final run of statements uses its owner's closer.

```text
use       := use Atom [as Name enduse]
binding   := let Pattern [: Type] [= Expr]
local     := Binding [otherwise Body endlet]
return    := return Expr
unary     := try Unary | await Unary | Primary
if        := if Expr do Body {elseif Expr do Body} [else Body] endif
match     := match Expr Case {Case} endmatch
Case      := case Pattern [when Expr] do Body endcase
block     := block Body endblock
```

This is explanatory notation. Brackets indicate optional pieces and braces
indicate repetition here only. Preserve the source restrictions on `return`,
`try` and `await`. `return try await e` associates to the right. For a
callable returning `(Option I32)` it works if `await e` yields
`(Option (Option I32))`. With just `(Option I32)` the success value would
be an I32 and fail the return check. Use `return await e` to forward a
single carrier unchanged. No implicit return appears in a callable. No standalone
`do` block competes with a body marker. `block` preserves expression blocks.

- A binding must have a type, an initializer or both. Only an interface
  constant declaration may omit the initializer. Locals require a value.
  A simple `use` and local `let` have no closer. An alias or fallback
  introduces its owner's closer. Module `let` uses the same binding head
  and can instead have `visibility` or `doc` after its initializer, followed
  by `endlet`. Validate allowed clauses by scope. Preserve import ordering.
- With `p: Bool` and `v: I32`, the `else` in `if p do let x = v else void endif` belongs to
  `if`. Reusing it for an optional fallback would require looking past a
  whole body to decide whether to expect `endlet`. `otherwise` removes the
  local conflict. A fallback still requires a refutable pattern and must
  leave on every path. Its binders become visible only after success.
- `elseif` and `else` are sibling delimiters inside one conditional. Only
  the first true branch runs. Each has its own scope. Omitting `else` is
  legal only in discarded position, with branches yielding Void or Never.
  Otherwise require a final `else` and one result type for all completing
  branches. `else if` starts a nested expression with its own `endif`.
  A general `cases` adds a repeated wrapper to the common two-way test
  and overlaps `match`. [Exploration](pilot/README.md) found no clear gain.
- **Guard semantics accepted in S7.1.** The `case … endcase`
  form has an optional `when` guard and a statement body. Evaluate the
  subject once and test arms in order. Only a successful pattern makes
  its bindings available to the certified Bool predicate. A false result
  continues to the next arm. Only unguarded arms contribute to coverage.
  An earlier unguarded covering arm can make a guarded arm unreachable.

This function uses `adjust` from the first example in the same module.

```text
fn adjustPositive {item: (Option I32)} result: I32
  do
    match item
      case (Option.some value = n) when (Ordered.greater n 0i32) do
        return (adjust n)
      endcase
      case (Option.some value = _) do return 0i32 endcase
      case (Option.none) do return 0i32 endcase
    endmatch
endfn
```

For a positive payload the first arm runs. For zero or a negative payload
the first pattern succeeds but its guard fails, so the second arm runs.
For `none` the first guard is never evaluated. Removing the second arm
leaves the match non-exhaustive.

## Declarations, contracts and the rest of the surface

```text
fn larger {a: T b: T} selected: T
  generic {T}
  where T: Ordered
  do
    return if (Ordered.greater a b) do a else b endif
endfn
```

The caller supplies `write` as a procedure argument. Its type records the
same [effect ceiling](../../../spec/03-effects.md#effect-ceilings) as `visit`.

```text
use @std.io.StdoutText
use @std.io.IoError

proc visit {
  input: Str
  write: (Proc {Str} (Result Void IoError) {StdoutText})
} outcome: (Result Void IoError)
  performs {StdoutText}
  do
    return await (write input)
endproc

proc run {out: StdoutText input: Str} outcome: (Result Void IoError)
  performs {StdoutText}
  do
    let write = procLambda {text: Str} sent: (Result Void IoError)
      performs {StdoutText}
      do
        return await (StdoutText.write out text)
    endprocLambda
    return await (visit input write)
endproc
```

`run` receives the grant `out` and the anonymous procedure captures it.
`performs` limits the effects a body can perform. It supplies neither the
callback nor the grant. Both procedures pass the write result back to the
caller, including any I/O error. See the [callback case](../../../../conformance/cases/EFFECT/V2-EFFECT-callback-row-exact/tree/src/app/main.vib)
and the [standard write signature](../../../../conformance/cases/EFFECT/V2-EFFECT-std-each-interface/tree/src/app/main.vib)
in today's syntax.

A named callable takes a name, a parameter vector (even `{}`),
and a result binding. Its anonymous counterpart drops exactly the name.
No `takes`, `labelled`, `returns` or `be` in these positions. The result
name is available only to the postcondition, including its consequence.
A generic header clause binds throughout the signature, independently of
text order. Type parameters stay explicit even without bounds. `generic`
avoids interpreting the first application after a name as a binder list.

| Owner | Operand and clause inventory |
| --- | --- |
| `fn`, `proc` | Signature, optional `generic`, bounds, guards, declaration metadata and a final `do` body. A bare interface signature ends at its result type. A clause or body requires `endfn` or `endproc`. External definitions have provider clauses instead of a body. |
| `lambda`, `procLambda` | Same parameters, result, generics, bounds, guards and mandatory body. No name, visibility, docs, provider or self-reference. Each ends with its own typed closer. |
| Effects | Only `proc`, `procLambda` and `test` admit `performs {…}`. Omission still means the empty ceiling. Calling a procedure builds a plan. `await` runs it in an authorized context. |
| `type` | One type binding, optionally followed by clauses or a `do` member body. Only an interface declaration may omit `= Type`. A nominal definition can supply an [`enum {…}`](enums.md). Only clauses or a body require `endtype`. |
| `interface` and `impl` | Name and optional generics for an interface, a single interface type for an implementation. Introduce a sequence of members with `do`. A clause or body requires `endinterface` or `endimpl`. Use `type` for associated types and `let` for associated constants. |
| `test` | String name and explicit `{}` or `{world: TestWorld}`, optional ceiling, `do` body and `endtest`. Preserve test-only authority and exit rules. |
| Metadata | Preserve `visibility`, `representation`, `role`, `external`, `symbol`, `native`, `doc`, restricted owners, tag sets and literal classes. `(Intrinsic @i32)` remains library-only. |

Use one schema per opener. In particular `fn` always consumes a name,
`lambda` never does, `enum` takes a record of alternatives and `case`
consumes a pattern. Clauses such as `do` are structural markers, not independently
invocable macros. Vector entries and clauses can repeat only where declared.
A fixed operand can itself be a complete assignment or signature. Stop
after that operand unless a labelled clause or variadic body follows.
Exactly those forms with a clause or body take their owner's typed closer.
Apply the rule to what is written. `type Item`, `type Item = U8` and a
bare interface signature have no closer. A default parameter inside the
parameter vector belongs to that operand. A `performs` clause belongs
to the procedure and requires `endproc` even on a bodyless member.

The draft uses `do` to begin a member sequence. In `type Score = I32 fn …`
the function is a sibling of Score. In `type Score = I32 do fn … endfn
endtype` it is a member. Both parses are independent of indentation.
A body's `do` shares its owner's closer. Nested `case` owns its own sequence.
Call parentheses always close, including nullary calls. A variadic body
is a sequence of statements. Runtime variadic parameters and calls remain
excluded for v0.0.3. A list is a single ordinary argument.

### Interface members

The same declaration head works in each scope. The enclosing form
determines which parts are required. There is no extra keyword to mark
a missing definition.

```text
interface Packet do
  type Item
  let width: U64
  fn read {packet: Self} result: Item
endinterface

type Octet = U8 do
  impl Packet do
    type Item = U8
    let width: U64 = 8u64
    fn read {packet: Self} result: Item
      do
        let (Octet value) = packet
        return value
    endfn
  endimpl
endtype
```

- `type Item` requires a choice. `type Item = U8` selects
  the existing U8 type. `(Packet.read (Octet 7u8))` therefore returns
  `7u8`. The outer `type Octet = U8 do … endtype` defines a nominal wrapper.
  Keep the existing [associated type rules](../../../spec/02-type-system.md#associated-types).
- A bodyless `fn` or `proc` in an interface requires an implementation.
  A `do` introduces a default body, even if empty. An empty body fails the
  return check. Outside interfaces, ordinary definitions still require a
  body. Preserve the [external definition rules](../../../spec/01-source-language.md#external-definitions).
- **Constant semantics.** The interface requires a named, typed
  constant. Each implementation supplies it once with the same type after
  substitution and a [constant expression](../../../spec/02-type-system.md#constant-expressions-and-constant-patterns).
  Both bindings end after their assignment form. Reject unknown, duplicate,
  missing, mistyped and cyclic definitions. The name shares the interface
  member namespace. A local or module `let width: U64` still lacks a value.

The active language already has associated types and bodyless members.
Associated constants extend it. The [executable example](examples/tests/examples.vib)
omits the two constant bindings in Packet and Octet.

### Associated constant lookup

Write the same interface reference between the dots that appears after
`impl`. For the example above, `Octet.Packet.width` is `8u64`. An applied
interface keeps its prefix type application, including all positional
arguments. The receiver and member stay outside the parentheses.

```text
interface Encoding generic {Unit} do
  let width: U64
  let zero: Unit
endinterface

type Wire = U32 do
  impl (Encoding U8) do
    let width: U64 = 8u64
    let zero: U8 = 0u8
  endimpl
  impl (Encoding U16) do
    let width: U64 = 16u64
    let zero: U16 = 0u16
  endimpl
endtype

fn widths {} bits: {U64 U64} do
  return {Wire.(Encoding U8).width Wire.(Encoding U16).width}
endfn
```

`(widths)` returns `{8u64 16u64}`. Both constants have the same result
type. The interface argument selects the implementation. Substitution
also gives `Wire.(Encoding U16).zero` type U16 and value `0u16`.

- Parse `.(` as the start of an applied interface in this path. Consume
  the complete type application and the following `.member`. This is one
  constant reference. It takes no runtime receiver and introduces no
  postfix call or expression grouping.
- Use the [implementation key](../../../spec/02-type-system.md#implementations)
  consisting of the receiver type, interface and positional type arguments.
  Require a known concrete receiver or a type parameter with that bound.
  Associated type choices belong to the selected implementation. Reject
  labels in this selector just as in an `impl` target.
- **Canonical rule.** Require the arguments even with a single
  implementation. `Wire.Encoding.width` is incomplete. Adding another
  implementation must leave an existing reference valid. Reject a missing
  key such as `Wire.(Encoding U32).width`, wrong arity and redundant
  parentheses in `Octet.(Packet).width`. Never infer the key from the
  expected result type or the number of visible implementations.

The [study](composition/README.md#associated-constants) tested qualification
with plain interface names. The owner supplied the applied spelling after
the study. Step 01 must specify exported contracts, tooling and compiled representation.

### Bounds and invariants

S6.1 permits separate bounds on different
parameters and rejects `where T: {I J}` as well as two bounds on the same
parameter. Use `where T: I` for an interface requirement and
`invariant predicate` for construction. Preserve the existing predicate's
callable shape. Retire `given`. The [declaration test](keywords/README.md#declaration-repair)
compares both vocabularies with sharing `where`.

```text
type Batch = {item: T count: U32}
  generic {T}
  where T: Ordered
  invariant lambda {raw: {item: T count: U32}} ok: Bool
    do
      return (Ordered.greater raw.count 0u32)
  endlambda
endtype
```

The bound restricts `T` to ordered item types. The invariant checks the
representation's concrete U32 field. `(Batch item = "tea" count = 2u32)`
satisfies both. A zero count fails the static obligation even though Str
implements Ordered. An unproved count needs evidence before construction.

### Contract guards (S8)

Today's [guard rules](../../../spec/02-type-system.md#guards-with-else)
allow one precondition. The original draft kept one `requires … else`
exclusive to avoid competing early returns. S8 permits repeated checks
and resolves priority by source order.

```text
fn validate {known: Bool enabled: Bool} status: Str
  requires known else "unknown" endrequires
  requires enabled else "disabled" endrequires
  do
    return "ok"
endfn
```

Evaluate predicates in source order. The first false predicate returns
its consequence once and skips later checks, the body and `ensures`.
Thus `(validate false false)` returns `"unknown"`. Reversing the two
clauses changes that result. For a procedure run the checks on every
`await`. Preserve order in interface implementations, callable values,
exported contracts and tooling. Reordering is a behavior change.

Put all bare `requires` first. Each is a separate
proof obligation at the call or plan construction, with its own source
span. The caller proves all of them even if an entry check could return
early. A runtime check cannot discharge a static obligation. Conversion
to a callable value requires the parameter types alone to establish
every bare precondition under the existing
[conversion rules](../../../spec/02-type-system.md#guards-and-callable-types).
A caller can rely on a proved body postcondition only when it can also
establish that no entry check returned early, subject to GUARD-7.

Allow at most one `ensures` per callable, one `invariant` per type and
one `performs` per eligible declaration. Predicates and consequences require certification.
Each `requires` or `ensures` consequence has the callable's result type.
In `invariant predicate else value endinvariant` the consequence is a
constant error value. The [study](composition/README.md#contracts) supports
keeping the failure path next to each test as a design preference. The
comparison was inconclusive across models. The owner chose ordered entry checks.

### A complete teaching example

The [transfer task](composition/transfer.md) combines three rules. Finish
the type assignment before adding clauses. A bare `ensures` consumes
one predicate, while a consequence adds a closer. Override a default by name.

```text
type Entry = {key: K rank: U32} generic {K} where K: Ordered endtype

fn approve {known: Bool enabled: Bool = true} accepted: Bool
  requires known else false endrequires
  requires enabled else false endrequires
  ensures accepted
  do return true
endfn

fn probe {} flags: {Bool Bool} do
  return {(approve true) (approve true enabled = false)}
endfn
```

`(probe)` returns `{true false}`. The body proves `accepted` by returning
`true`. The second call returns `false` on entry and skips that postcondition.
This illustrates S8. The [current-language test](composition/witness.vib)
combines the two checks because both have the same fallback.

## VIBON and tools

S2 settles the shared value delimiters and empty dictionary. The precise
canonical spacing, diagnostic spans and version boundaries below still
need the specification review in [step 01](steps/01.md).

```text
{ids = [3i32 8i32] sizes = ["s" = 4i32 "m" = 9i32] rest = [=]}
```

In source, an expected type of
`{ids: (List I32) sizes: (Dict Str I32) rest: (Dict Str I32)}` fixes the
empty dictionary's key and value types. For VIBON, assume a schema with
these required fields in this order and no defaults. This example shows
input order before canonical sorting. A document still
holds exactly one data value. Retain strings, characters, numeric suffixes,
booleans, void, atoms, tuples, lists and the data-only recursion inside
atom parts such as `@a.({x = 1i32})`. An atom part's parentheses after
`@` or `.` belong to the atom lexer. No free identifier values, operations,
type annotations, calls or macros in data. Preserve the source/VIBON
difference on duplicate keys (last value wins in source, decoded duplicate
rejected in VIBON). Keep typed ordering, opaque key order, field order
and default omission. Canonical output uses a space on each side of `=`
except `[=]`. The same example with schema order as shown and Str keys
serializes `"m"` before `"s"`. Retain the canonical one-line encoding and
no terminal newline. Human-readable formatting remains separate.

Changing canonical bytes affects project and lock documents, schemas
expressed in VIBON, atom text, identities, revisions, approvals, traces,
build records, fixture expectations and embedded source strings. Inventory
every consumer and decide version boundaries explicitly. Preserve registered
tag spellings unless separately versioned. Keep JSON protocols JSON.
Re-author active inputs in the same cutover, with no dual reader, auto
migration or changes to historical evidence.

Keep UTF-8 and separator diagnostics, `//` comments, doc strings, number
ranges, names, discards, import resolution, case convention and field access.
Use contextual markers only at a unique clause boundary. The lexer keeps
an identifier, and the parser assigns its role after consuming the required
operand. A marker that could also begin the next statement cannot use this
rule. Reserve `otherwise` because a simple binding can end just before it.
In `case when when (Ordered.greater when 0i32) do … endcase` on an I32,
the first `when` is the binder, the second the marker and the third a
reference. A later unguarded arm must cover other integers. Prefer clearer
binder names in examples. `invariant` follows the same rule at a type
clause boundary. `{when = 2i32 invariant = 3i32 variant = 4i32}` is ordinary
data. The [lexer audit](keywords/README.md#identifier-cost) found 489
`variant` fields. Keep independent openers and typed closers reserved.
Reject a mismatched closer at the innermost owner.
Preserve invalid bytes on formatting, comment attachment, two-space indent,
88-column wrapping and parse/format/parse identity. Format a multiline
call with its head after `(`, one argument per continued line and a matching
`)`. Keep evaluation order, including default selection and nested calls.

The tooling contract needs explicit nodes for a call's head, argument slots,
clauses, binders, closures, branch spans and recovery. Replace assumptions
that a postfix chain or successive signature sections identify the source.
Check edit selection, related spans, schema and fragment rendering, source
maps, hover/context, revision rejection and transactional repair. Re-run
interpreter, stepper and native comparisons after the final cutover.
No changes to memory, authority, scheduling, ABI or execution semantics
follow from a new spelling alone.
