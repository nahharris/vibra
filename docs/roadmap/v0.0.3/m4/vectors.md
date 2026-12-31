# Independent examples for the syntax freeze

These are hand-written expectations for [step 01](steps/01.md), separate
from the agent experiments. Each row is an independent fragment in the
stated context. Tree descriptions identify owners and operands. Step 01
must still assign schema names, spans and diagnostic codes. Use fresh
tasks for the held-out comparison.

## Ownership and application

Assume `p` is Bool and `v` is I32. The first conditional is discarded.

| Fragment | Expected interpretation |
| --- | --- |
| `if p do let x = v else void endif` | The true arm contains a complete binding. The conditional owns the else. |
| `let y = if p do v endif` | Reject the missing alternative for a used result. |
| `type Score = I32 fn read {} n: I32 do return 0i32 endfn` | Two module declarations, independent of the line break before fn. |
| `type Score = I32 do fn read {} n: I32 do return 0i32 endfn endtype` | One type with one member. |
| `type Score = I32 endtype` | Reject the stray closer after a complete assignment. |
| `(I32.sub v -2i32)` | A call with two operands. The sign belongs to the second literal. |
| `(I32.sub v(negative))` | Reject the missing separator. Never manufacture another argument. |
| `(I32.sub v (negative))` | With a nullary I32 function negative, the second argument is its call. |
| `(adjust 8i32 scale = 5i32)` | With [adjust](surface.md#a-page-to-teach-from), one positional and one labelled argument yield 30i32. |
| `(adjust scale = 5i32 8i32)` | Reject the positional argument after the label. |

## Enums, selection and contracts

Use the [Shape declaration](enums.md), [Wire implementations](surface.md#associated-constant-lookup)
and [validate function](surface.md#contract-guards-s8) in isolated modules.

| Fragment or change | Expected interpretation |
| --- | --- |
| `(Shape.empty)` / `(Shape.empty {})` | Zero slots. Supplying an empty tuple is an extra argument. |
| `(Shape.rectangle x = 3i32)` | Reject a missing field in construction. In a pattern the same spelling tests x and omits y. |
| `let a: enum {hit: I32 miss: {}} = (.hit 6i32)` | The annotation supplies the alternatives. Swapping their order preserves the anonymous type. |
| `let a = (.hit 6i32)` | Reject the absent expected type. A single constructor cannot determine the alternative set. |
| A match with a guarded hit and an unguarded miss only | Reject missing unconditional coverage of hit. If a later unguarded hit exists, a false guard continues to it. |
| `Wire.(Encoding U8).width` / `Wire.(Encoding U16).width` | One constant reference each. The interface argument selects 8u64 or 16u64. |
| `Wire.Encoding.width` | Reject missing positional type argument even after removing the U16 implementation. |
| `Wire.(Encoding U32).width` | Well-formed application with no matching implementation. |
| `(validate false false)` | Return `"unknown"`. Swapping the clauses changes the result to `"disabled"`. |
| `(probe)` in the [teaching example](surface.md#a-complete-teaching-example) | Return `{true false}`. The second call exits before the body and the postcondition. |

## Data bytes

For each accepted row the right column is literal UTF-8 with no BOM or
terminal newline. The record uses the [example schema](surface.md#vibon-and-tools).
Use a list of I32, a dictionary from Str to I32 and an atom respectively for
the next three rows. Keep the input and expected bytes independent of the writer.

| VIBON input | Expected bytes or rejection |
| --- | --- |
| `{ids = [3i32 8i32] sizes = ["s" = 4i32 "m" = 9i32] rest = [=]}` | `{ids = [3i32 8i32] sizes = ["m" = 9i32 "s" = 4i32] rest = [=]}` |
| `[]` | `[]` |
| `[=]` | `[=]` |
| `@a.({x = 1i32})` | `@a.({x = 1i32})` |
| `["s" = 1i32 "s" = 2i32]` | Reject duplicate keys in data. The same source dictionary retains 2i32. |
| `["s" = 1i32 2i32]` | Reject a list item in a dictionary. |
| `{x = (I32.add 1i32 2i32)}` | Reject an application in data. |
| `[:]` | Reject the obsolete empty dictionary. |
