# One type form for named and anonymous enums

**Proposal S7.2–S7.3, 2026-12-29.** The owner suggested applying `enum`
to a record of alternatives. Adopt that shape in the design draft. The
[charter](../../../spec/00-charter.md#deliberate-exclusions) currently
excludes anonymous variants. No compiler support is claimed.

```text
type Shape = enum {
  circle: I32
  rectangle: {x: I32 y: I32}
  empty: {}
}

fn measure {shape: Shape} result: I32
  do
    match shape
      case (Shape.circle r) do return r endcase
      case (Shape.rectangle x = w y = h) do return (I32.mul w h) endcase
      case (Shape.empty) do return 0i32 endcase
    endmatch
endfn

fn measurements {} values: {I32 I32 I32}
  do
    let disk = (Shape.circle 4i32)
    let box = (Shape.rectangle x = 3i32 y = 7i32)
    let blank = (Shape.empty)
    return {(measure disk) (measure box) (measure blank)}
endfn
```

`(measurements)` returns `{4i32 21i32 0i32}`. A record has
all its fields. An enum selects exactly one case, even if several have
equal payload types. The braces reuse the field-list grammar and retain
source order. `enum` consumes one complete operand in type position.
The closing brace completes the assignment. Neither `enum` nor `type`
has a clause or body here. The following `fn measure` is a module
function. A `do` after the brace would introduce members of Shape
and require `endtype`. There is no `endenum`, separate declaration-level
`case` or `variant`, or user macro expansion.

## Payload convention

The declaration fixes each case's calling convention. Use one spelling
for construction and the corresponding pattern. Arity comes from the
written signature before substitution. For the last two rows assume
`type Mark = enum {point: {I32 I32}}` and
`type Reply = enum {done: Void}`. In the construction column
`w`, `h`, `x` and `y` are I32 inputs. The pattern column introduces fresh
binders.

| Written case | Construction | Pattern |
| --- | --- | --- |
| `empty: {}` | `(Shape.empty)` | `(Shape.empty)` |
| `circle: I32` | `(Shape.circle 4i32)` | `(Shape.circle r)` |
| `rectangle: {x: I32 y: I32}` | `(Shape.rectangle x = w y = h)` | `(Shape.rectangle x = w)` |
| `point: {I32 I32}` | `(Mark.point {x y})` | `(Mark.point {a b})` |
| `done: Void` | `(Reply.done void)` | `(Reply.done _)` |

- `{}` supplies zero slots. A nonempty written record supplies named
  slots. Every other type supplies one positional slot, including a tuple,
  a named record type, an enum or a type variable. Preserve existing named
  field omission in patterns and require all fields at construction.
- In `type Box = enum {some: T} generic {T} endtype`, `some: T` always
  receives one argument. Even if `T` becomes a record,
  use `(Box.some {x = 1i32})`. The form `(Box.some x = 1i32)` belongs
  to a declaration with a written field `x`. Preserve the slot shape in
  type identity so substitution cannot make these two interfaces equal.
- Preserve the [library's case order and field labels](../../../../stdlib/src/std/option.vib).
  The representation of `Option` in the standard library would start with
  `type Option = enum {none: {} some: {value: T}} generic {T}`, followed
  by the existing role and visibility, then `do` and members before
  `endtype`. Application
  code uses `(Option.some value = x)` and cannot redeclare the prelude type.
  Use `{value: {}}` when a case
  must carry one named empty-tuple value.
- A uniform one-argument alternative would require
  `(Shape.rectangle {x = w y = h})` and `(Shape.empty {})`. It simplifies
  substitution but loses existing labelled and nullary constructor shapes.
  The [probe](keywords/README.md#enum-probe) tested the first three shapes
  and a generic case. The [follow-up](composition/README.md#enum-payloads)
  compared both conventions. Each scored 40/56. Retain expanded cases
  for consistency with the library. The experiment gives no model-wide
  preference and leaves anonymous type identity open.

## Anonymous use

```text
fn example {} result: I32
  do
    let response: enum {hit: I32 miss: {}} = (.hit 6i32)
    match response
      case (.hit n) do return n endcase
      case (.miss) do return 0i32 endcase
    endmatch
endfn
```

`(example)` returns `6i32`. Replacing the initializer with `(.miss)`
selects the second arm and returns `0i32`.

Recommend `.hit` only as a constructor or pattern head. The leading dot
has no expression on its left. The expected anonymous enum supplies the
owner at a binding annotation, parameter, field or return slot. A pattern
uses the scrutinee's type. Reject `let x = (.hit 6i32)` because the value
alone cannot identify the other cases. Never infer a union from branches.
Keep `(Shape.circle r)` mandatory for a named type. A matching anonymous
shape does not grant access to a private constructor.

**Identity.** `type Shape = enum {…}` names the sum directly, with its own
nominal identity, static members and representation visibility. Avoid
wrapping an anonymous value in another constructor. A bare `enum {…}` in
a parameter, field or annotation is structural and has no members. Require
a nonempty list of unique case names. Compare anonymous types by the ordered
list of case names, slot shapes and exact types after sorting anonymous
cases and their named slots by UTF-8 name bytes. This follows the existing
[structural record rule](../../../spec/02-type-system.md#structural-types).
Reordering `hit` and `miss` preserves the anonymous type. Use that canonical
order for tags, rendering and the first missing case in diagnostics.
Nominal cases and fields retain declaration order. Neither ordering rule
changes evaluation order or arm priority. No widening, implicit nominal
conversion or structural derivation of interface instances.

**Safety and tools.** Check exhaustiveness over inhabited cases. A false
`when` continues and a guarded arm alone never covers a case. Keep
whole-enum invariants excluded. Payload types can enforce their own
invariants. VIBON stays data-only. Reject source constructors in data.
Preserve the existing [nominal value contract](../../../spec/06-runtime.md#values)
for nullary and named-field cases. Scalar payloads and anonymous type
descriptors require explicit machine schemas, canonical order, diagnostic
spans, origin maps and executable parity. Never silently encode a positional
slot as an ordinary field called `value`. Cover identity after substitution,
missing expected type, duplicate cases, unknown labels, wrong arity, private
access, comment-preserving formatting and revision-bound edits.

## Release disposition

Treat the declaration spelling and anonymous structural types as separate
commitments. The first is useful even if the second needs a later gate.
The [type chapter](../../../spec/02-type-system.md) currently permits only
named fields or none for declared cases. Even `circle: I32` expands that
contract. Reopen the [previous deferral](../../scratchpad/blue-sky/debate/ledger.md)
explicitly before implementation. Reconcile chapters 00–07, manual,
standard library, tooling schemas, both suites and qualification in the
[work plan](README.md#step-table). No old syntax alias or automatic upgrade.
