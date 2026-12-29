# Vibra and VIBON syntax draft

**Design, 2026-12-29.** The owner accepted [four decisions](../contracts.md#round-1-decisions)
for this draft. The [charter](../../../spec/00-charter.md) and
[source chapter](../../../spec/01-source-language.md) still govern the
compiler. The [model results](study/README.md) explain the evidence.

## Accepted direction

| Decision | Example | Consequence |
| --- | --- | --- |
| S1 · Prefix application | `(I32.mul x y)`, `(List T)`, `(Celsius x)` | Values, types and constructor patterns put the head first. Arithmetic uses named calls. |
| S2 · Types and values | `{size: I32}`, `{size = 2i32}`, `["a" = 1i32]`, `[=]` | Value syntax changes in source and VIBON together. Requalify canonical bytes. |
| S3 · Branch ownership | `if p do a elseif q do b else c endif`, `otherwise … endlet` | A used conditional requires `else`. A binding fallback has its own keyword. |
| S4 · Anonymous callables | `lambda … endlambda`, `procLambda … endprocLambda` | Each opener identifies one callable kind without inspecting its effect row. |

The examples below combine these decisions with [open proposals](../contracts.md#remaining-decisions).
In particular, parameter layout, argument ordering, generic bounds, match
guards and the remaining declaration keywords still need review.

## A page to teach from

Read the first word to know what follows. A keyword selects a built-in
form. An opening parenthesis starts an application. The colon introduces
a type. The equals sign supplies a value or a subpattern. A bare function
name passes the function itself.

```text
use @std.some.lib
use @some.other.lib as other enduse

fn adjust {n: I32 scale: I32 = 3i32} r: I32
  do
    return (I32.mul (I32.sub n 2i32) scale)
endfn

let base = (adjust 8i32)
let high = (adjust 8i32 scale = 5i32)
let run = lambda {x: I32} y: I32 do return (adjust x) endlambda
let ys = (transform xs lambda {u: I32} z: I32 do return (norm u) endlambda)
let idle = procLambda {} result: Void do return void endprocLambda
let plan = (idle)

let label = if hot do "hot" elseif warm do "warm" else "cold" endif
if ready do
  (open)
  if trace do (log label) endif
elseif stale do
  (reset)
endif

let (Option.some value = head) = (items 0u64) otherwise
  return 0i32
endlet
return try await (readNext handle)
```

These are independent fragments. The short bindings and control forms
are inside suitable bodies. Imports, surrounding signatures and declarations
of example names are omitted. In `(transform xs lambda … endlambda)` the
second argument starts at `lambda`. A wrapper pair there would invoke the
new function immediately. In the next example, `(idle)` builds a plan
even though the procedure needs no effects. Show both examples in context.

## One rule per position

Three composition rules suffice for the recommended surface. Literals,
paths, products and collections supply the leaves and containers. Arithmetic
uses ordinary calls. These examples spell the same concepts in every context.

| Position | Candidate | Boundary |
| --- | --- | --- |
| Typed binding | `let x: T = v` | Local type may be inferred. A module binding requires one name, a type and a pure initializer. |
| Record type and value | `{x: I32 y: I32}` and `{x = a y = b}` | All entries have the same shape. No defaults in types or annotations in values. |
| Parameter | `n: I32` or `rate: I32 = 2i32` | Required irrefutable patterns first. Defaults only on names, constant, independent of parameters. |
| Argument | `(fee n rate = 4i32)` | Positional first, then unique labels. Defaults belong to the selected callable. Never reorder effectful arguments to migrate old interleaving. |
| Constructor and pattern | `(Option.some value = x)`, `(Option.none)` | Keep named fields, including single-field cases. A wrapper like `(Celsius x)` stays positional. A pattern binds, a value constructs. |
| Record pattern | `{name = n}` | Match fields by name. Preserve omissions, coverage and shadowing rules. |
| Tuple, list, dictionary | `{a b}`, `[a b]`, `["k" = v "k2" = w]` | The first complete item followed by `=` selects a dictionary. Mixed entries fail. Keys can be complete expressions in source. |
| Empty shapes | `{}`, `[]`, `[=]` | Empty tuple, list and dictionary respectively. No empty record spelling. |
| Type application | `(List T)`, `(Result (List T) E)`, `(Iter Item: U8)` | Named type slots use `:`. Keep existing restrictions on associated-type choices and implementation heads. |
| Callable types | `(Fn {I32 scale: I32} I32)`, `(Proc {Str} Void {Write})`, `(Intent T {Read})` | Required inputs are types, optional ones have names. No default values in the type. Preserve row position and omitted-row diagnostics. |

An equals sign belongs to its enclosing production. `x = y` is never an
expression or a mutation. Equality remains a call. No punctuation is
inferred from indentation. A label has an identifier on its left in calls
and records. A dictionary key need not be an identifier. A type annotation
is meaningful only where a type is admitted. Thus `(f a = b)` has one
labelled argument and `(f a b)` has two positional arguments. The proposed
ordering rule in S5 would reject `(f a = b c)`. Constructor fields can be
mandatory labels even though ordinary callable labels have defaults.

## Calls, operators and boundaries

```text
f                          // value
(f)                        // invoke with zero arguments
(f g (x))                  // pass g, then the result of calling x
((pick flag) x)            // call the function selected by pick
((lookup table key).run x) // select a field on a result, then apply it
(table key)                // collection lookup, still yields an Option
(I32.sub a -2i32)          // subtraction of a signed literal
```

Read a complete callee, then complete arguments up to `)`. Evaluate the
callee once, then written arguments once in source order. A field selection
binds to the complete form on its left. Nothing consumes a following `(`
as a postfix call. In `(send f(x))` the potential typo is *two* arguments,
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
let       := let Pattern [: Type] = Expr [otherwise Body endlet]
return    := return Expr
unary     := try Unary | await Unary | Primary
if        := if Expr do Body {elseif Expr do Body} [else Body] endif
match     := match Expr Case {Case} endmatch
Case      := case Pattern [when Expr] do Body endcase
block     := block Body endblock
```

This is explanatory notation. Brackets indicate optional pieces and braces
indicate repetition here only. Preserve the source restrictions on `return`,
`try` and `await`. `return try await e` means return the result of trying
the awaited plan. No implicit return appears in a callable. No standalone
`do` block competes with a body marker. `block` preserves expression blocks.

- A simple `use` and local `let` have no closer. An alias or fallback
  introduces its owner's closer. Module `let` uses the same binding head
  and can instead have `visibility` or `doc` after its initializer, followed
  by `endlet`. Validate allowed clauses by scope. Preserve import ordering.
- In `if p do let x = v else (skip) endif` the token `else` belongs to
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
- **Proposed in S7 and S7.1.** `case` is a nested form with its own
  optional guard and statement body.
  Evaluate the subject once, test arms in order, expose bindings to the
  guard, continue on false. A guard cannot establish exhaustiveness.
  An earlier unguarded covering arm can make a guarded arm unreachable.
  Proposed `when` requires a certified Bool predicate. Guarded arms change
  semantics and need a separate contract before adoption.

```text
match item
  case (Option.some value = n) when (Ordered.greater n 0i32) do
    return (adjust n)
  endcase
  case (Option.some value = _) do return 0i32 endcase
  case (Option.none) do return 0i32 endcase
endmatch
```

The second arm is necessary even when the first pattern matches every
`some`. Without approval for guards, use a nested `if` inside one `some` arm.
This preserves existing coverage semantics without inventing a fallback.

## Declarations, contracts and the rest of the surface

```text
fn choose {a: T b: T preferLeft: Bool = true} selected: T
  generic {T}
  where T: Ordered
  do
    return if preferLeft do a else b endif
endfn

proc visit {input: Str} result: Void
  performs {Write}
  do
    await (write input)
    return void
endproc

let action = procLambda {input: Str} result: Void
  performs {Write}
  do
    await (write input)
    return void
endprocLambda
```

The generic and effect names illustrate syntax, with suitable declarations
in scope. A named callable takes a name, a parameter vector (even `{}`),
and a result binding. Its anonymous counterpart drops exactly the name.
No `takes`, `labelled`, `returns` or `be` in these positions. The result
name is available only to the postcondition, including its consequence.
A generic header clause binds throughout the signature, independently of
text order. Type parameters stay explicit even without bounds. `generic`
avoids interpreting the first application after a name as a binder list.

| Owner | Operand and clause inventory |
| --- | --- |
| `fn`, `proc` | Signature, optional `generic`, bounds, guards, declaration metadata and a final `do` body. A bodyless abstract member uses an explicit `abstract` clause and its owner's closer. External definitions have provider clauses instead of a body. |
| `lambda`, `procLambda` | Same parameters, result, generics, bounds, guards and mandatory body. No name, visibility, docs, provider or self-reference. Each ends with its own typed closer. |
| Effects | Only `proc`, `procLambda` and `test` admit `performs {…}`. Omission still means the empty ceiling. Calling a procedure builds a plan. `await` runs it in an authorized context. |
| `type` | Name, optional `generic`, either `of Type` or repeated `variant name {fields}` (use `{}` for none), bounds, `invariant`, metadata and nested members. `endtype`. Reserve `case` exclusively for a match arm. |
| `interface` and `impl` | Name and optional generics for an interface, a single interface type for an implementation. Contained declarations end at `endinterface` or `endimpl`. Replace associated `type` overloads by `associated Item` for a declaration and `chooseType Item: U8` for a choice. Both have fixed arity. |
| `test` | String name and explicit `{}` or `{world: TestWorld}`, optional ceiling, `do` body and `endtest`. Preserve test-only authority and exit rules. |
| Metadata | Preserve `visibility`, `representation`, `role`, `external`, `symbol`, `native`, `doc`, restricted owners, tag sets and literal classes. `(Intrinsic @i32)` remains library-only. |

Use one schema per opener. In particular `fn` always consumes a name,
`lambda` never does, `variant` describes a constructor and `case` consumes
a pattern. Clauses such as `do` are structural markers, not independently
invocable macros. Vector entries and clauses can repeat only where declared.
The general closer rule is fixed positional forms stop at their last operand.
An opener owning named clauses or a sequence ends at `end` plus its exact
name. A body's `do` shares that closer. Nested `case` owns its own sequence.
Call parentheses always close, including nullary calls. A variadic body
is a sequence of statements. Runtime variadic arguments need a parameter
type, binding and evaluation contract. Pass a list for now.

**Bounds and invariants (S6 and S6.1).** Current `given {T: I}` expresses a bound
and `where` protects a type's invariant. Rename them together to `where T: I`
and `invariant predicate` if adopting the proposed vocabulary. Keep the
existing invariant predicate's callable shape. For multiple parameters use
one bound per clause. `where T: {I J}` cannot mean intersection without
new rules for member collisions, associated types and dispatch. Hold it
outside the spelling change. Retaining `given` and `where` in their current
roles costs less migration and is the fallback.

**Contract guards (S8).** Allow repeated static `requires predicate` in written order only after
defining their conjunction, individual failure spans and exported contract
identity. Keep one `ensures predicate`. Preserve consequences using
`requires p else value endrequires`, `ensures p else value endensures` and
`invariant predicate else value endinvariant`. Each consequence is one
expression. Keep a consequence-bearing precondition exclusive until priority
and admissibility are specified. Never turn an unproved obligation into an
implicit runtime check. Existing one-guard semantics remain the fallback.

## VIBON and tools

S2 settles the shared value delimiters and empty dictionary. The precise
canonical spacing, diagnostic spans and version boundaries below still
need the specification review in [step 01](steps/01.md).

```text
{ids = [3i32 8i32] sizes = ["s" = 4i32 "m" = 9i32] rest = [=]}
```

This shows source ordering, before canonical sorting. A document still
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
Review all new reserved words against source identifiers, data field names
and generated schemas. Reject a mismatched closer at the innermost owner.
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
