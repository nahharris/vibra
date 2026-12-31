# Values, types and control flow

Vibra code is a sequence of keyword-led forms. A function ends with `endfn`, an `if` with `endif`, and a binding with an `otherwise` fallback with `endlet`. A simple `let x = value` needs no closer. Whitespace separates operands. Indentation helps readers. Use `//` for line comments, PascalCase for type names, and camelCase for value names. Calls are written `(owner.member a b)`, with parentheses for application. Use named operations such as `(U64.add a b)` and `(Equatable.equal a b)` for arithmetic and comparison.

## Data and construction

| Shape | Type | Example |
| --- | --- | --- |
| Scalar | `I32`, `U64`, `Bool`, `Str`, `Void` | `-3i32`, `7u64`, `true`, `"note"`, `void` |
| Tuple | `{I32 Str}` | `{1i32 "note"}` |
| Record | `{name: Str count: U64}` | `{name: "note" count: 1u64}` |
| List | `(List I32)` | `[1i32 2i32]` |
| Dictionary | `(Dict Str I32)` | `["note": 1i32]` |
| Optional value | `(Option T)` | `(Option.some value = x)` or `(Option.none)` |
| Fallible result | `(Result T E)` | `(Result.ok value = x)` or `(Result.err error = e)` |

Use `(Bytes [195u8 169u8])` to pack a `(List U8)` and `let (Bytes items) = b` to unpack it. The native test harness runs both forms, `Bytes.length`, `Bytes.concat`, `Bytes.slice` and `Equatable.equal` on bytes. A [slice](../../conformance/cases/RUNTIME/V2-RUNTIME-bytes-slice/main.vib) uses the same bounds as a list. The first byte of this example is `195u8`, even though it is only the start of a UTF-8 character.

Text works the same way. Use `(Str ['h' 'é'])` to pack a `(List Char)` and `let (Str scalars) = s` to unpack it. Str.length counts Unicode scalars, not bytes or graphemes, and `(Str.slice s start end)` cuts between scalars with the bounds of a list. Str.toUtf8 gives the encoding, and Str.fromUtf8 gives `(ConversionError.invalidFormat)` for ill-formed UTF-8, such as an overlong, truncated or surrogate sequence. The native test harness runs both forms and every one of these operations, and the [boundary example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-str-scalar-boundaries/main.vib) keeps a text after unpacking it. Atoms are ordered by the UTF-8 bytes of their spelling, so the native test harness also builds a dictionary whose keys are atoms; see the [atom order example](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-atom-order/main.vib).

Give empty lists `[]` and dictionaries `[=]` an expected type, for example through a written binding or return type. Apply a list, a `Str` or a `Bytes` to a `U64` index, or a dictionary to a key, to get an `Option`. An index at or above the length and a missing key give `(Option.none)`, and an item that is itself `none` is `some` of it. The native test harness runs these lookups; see the [bounds example](../../conformance/cases/RUNTIME/V2-RUNTIME-lookup-list-bounds/main.vib) and the [nested option example](../../conformance/cases/RUNTIME/V2-RUNTIME-lookup-present-none/main.vib). `List.length` counts the elements, `List.append` and `List.concat` build a new list and leave their operands unchanged, and `(List.slice xs start end)` gives the half-open range `start..end` in `Option.some`, or `(Option.none)` when the start exceeds the end or the end exceeds the length; an empty range at the end is `some` of the empty list. The native test harness runs these four, and a result keeps its elements after the lists it came from are released; see the [slice example](../../conformance/cases/RUNTIME/V2-RUNTIME-list-slice-bounds/main.vib). A dictionary keeps one entry per key in key order: a later pair with an equal key replaces the value and keeps the earlier key, and `Dict.entries` gives the `{key value}` tuples in that order. The native test harness builds a dictionary literal whose key type has its own `Ordered.compare`, such as an integer or a nominal key, and runs `Dict.entries`; see the [integer key example](../../conformance/cases/RUNTIME/V2-RUNTIME-dict-integer-keys/main.vib). Use `value.field` to read an accessible record field. The native test harness evaluates the receiver once, yields the selected component, and keeps that value after the container is released.

Integer `add`, `sub`, and `mul` saturate at their type bounds. Choose checked arithmetic when the caller needs to handle overflow. For example, `(I32.divChecked 1i32 0i32)` returns a `(Result I32 ArithmeticError)` with the error `divisionByZero`. Dividing the signed minimum by −1 returns `overflow`, while the corresponding `remChecked` succeeds with zero. A checked shift by the width or more returns `invalidShift` even for zero.
Give an integer conversion its destination type. When every source value fits, use `let wide: I32 = (From.convert -1i8)`. Otherwise, import `@std.core.ConversionError` and use `let small: (Result I8 ConversionError) = (TryFrom.convert 300i32)`. This returns `err` with `outOfRange`. Changing the input to `127i32` returns `ok` with `127i8`.

`F32` and `F64` arithmetic is IEEE 754 at the width of the type: `(F32.add 16777216.0f32 1.0f32)` rounds to `16777216.0f32`, while the same sum in `F64` is exact. Division never traps: `(F64.div 1.0f64 0.0f64)` is positive infinity and `(F64.div 0.0f64 0.0f64)` is a NaN. Compare floats with the static members, because the float types implement neither `Equatable` nor `Ordered`. `F64.equal` is IEEE equality, so a NaN is unequal to itself and `0.0f64` equals `-0.0f64`. `F64.compareTotal` returns an `Ordering` over every value: `-0.0f64` comes before `0.0f64`, and a NaN comes after positive infinity. A program cannot tell one NaN from another; a result, an assertion and a comparison all see a single NaN. See the [zero ordering example](../../conformance/cases/RUNTIME/V2-RUNTIME-float-zero-order/main.vib).

A generic function can take its destination from the caller. In the [widening example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-alternating/main.vib), the bound `T: (From I16)` lets one function return either an integer or a package wrapper. For `TryFrom`, the first argument of `Result` gives the destination. In the [narrowing example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-result/main.vib), the same input of 300 fails at `I8` and succeeds at `I16`.

Write a number as text with `From` on `Str`, and read it back with `(TryFrom Str)`: `let text: Str = (From.convert -7i32)` gives `"-7"`, and `let n: (Result U8 ConversionError) = (TryFrom.convert "12")` gives `ok` with `12u8`. A parse accepts an optional minus for a signed type and ASCII decimal digits only. Any other text, such as `"+1"`, `"1_0"` or `"-1"` for an unsigned type, returns `invalidFormat`; well-formed digits outside the type, such as `"256"` for `U8`, return `outOfRange`. A float is written in its shortest round-trip form, such as `"0.1"`, `"1e20"` or `"-0.0"`, and every NaN as `"nan"`. `(Char.toU32 'A')` is `65u32`, and `Char.fromU32` returns `none` for a surrogate or a value above U+10FFFF. See the [round trip example](../../conformance/cases/TYPE-CONVERT/V2-TYPE-CONVERT-text-round-trip/main.vib).

Declare a nominal type with `type`. A wrapper such as `type Celsius = I32` is built with `(Celsius 21i32)`. A named record uses field labels at construction. A variant type uses constructors named after the type and case, such as `(Greeting.named name = "Ada")`. Cases with no fields still use parentheses. Keep representation visibility in mind when publishing types across modules. The native test harness builds a private wrapper in its owner, returns that value, and lets another module pass it back through a factory and a reader. Recursive declarations must have a finite representation according to the type checker. [Type system](../spec/02-type-system.md)

When you pass an atom singleton to a wrapper whose representation is `Atom`, the constructor widens it without changing its value. In the [nested wrapper example](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-nested-atom/main.vib), the native test harness returns a `Box` containing a `Rank` containing `@rank."A"`. It can show these wrappers when their contents are supported and any `invariant` clause has no `else`.

## Binding and branching

A local `let pattern = expression` evaluates its expression once and introduces immutable names. Write a type after the pattern when the binding needs an expected type. Names may not shadow visible names. A module-level `let` has a written type and a pure initializer. The first read initializes the value once per run. Every module that imports it shares that value. A function value, a closure whose body names the module value, and a labelled default that names it observe that same memoized value. Capturing the value reads it when the capture is built; naming it in a body reads it only when the body runs. You can refer to a later declaration as long as the dependencies form no cycle. The native test harness takes a tuple or record apart in a `let` and in a parameter pattern, including a nested product, a discarded child, and a record whose fields are written in another order. The selected child remains valid after the parent is released. A packed `Str` or `Bytes` wrapper pattern unpacks the characters or bytes.

Use positional patterns for tuples, field patterns for records, and named constructor patterns for variants and wrappers. A list pattern matches the stated length. `_` ignores a value. A constant module value can match its value in a pattern. A refutable binding needs an `else` that leaves the enclosing body. The initializer runs once. Even if the first field matches, the fallback can only use names already in scope before the binding. See the [nested fallback](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-let-else-nested/main.vib). See the checked examples for valid bindings and patterns. [Bindings](../../crates/vibra-cli/reference/examples/bindings.vib), [patterns](../../crates/vibra-cli/reference/examples/patterns.vib)

The native test harness preserves case names and field order, including when two cases have the same fields. It checks both branches of an `if` and every arm of a `match` before running the program. Only the selected branch or arm runs. A `match` evaluates its subject once and tries its arms in order; an arm whose nested pattern fails releases what it read and leaves the subject as it was for the next arm. Integer, `Bool`, `Str` and atom literals, constants and list patterns run natively too: a list pattern tests the length first and reads no element of a shorter or longer list. `Char` literal patterns do not run natively yet. See the [recursive tree](../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-recursive-list/main.vib), [conditional evaluation](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-if-selected-variant/main.vib) and [later arm](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-match-later-arm/main.vib) examples.

Use `if … then … endif` to guard statements. When an `if` supplies a value, write an `else` and make the branches that produce values agree on the type. A branch that returns from the function or calls a function returning `Never` supplies no value. If both branches leave, the whole `if` has type `Never`. In the [guarded example](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-never-join/main.vib), only the `else` branch can initialize `x`. Conditions are `Bool`. Ordinary calls such as `Bool.and` evaluate their arguments, so use a branch when evaluation itself must be conditional. A `match` takes the first matching arm and must cover all possibilities. A `do … enddo` expression gives a branch room for local bindings before its final value.

A callable returns with `return expression`. A statement expression must produce `Void` or leave the body. Use `let _ = …` for an intentional discard. Use `try` to unwrap success and return early on absence or error when the enclosing result can carry that failure. A result with a different error type is handled by matching and constructing the caller’s error. [Branches](../../crates/vibra-cli/reference/examples/branches.vib), [inventory example](../../crates/vibra-cli/reference/examples/inventory.vib)

The operand of `try` runs once. A failure skips the remaining operands and statements in this callable. An `ensures … else` guard still checks the failure and can replace it. For example, a function returning `(Result U8 Str)` can use `try` on a `(Result Bool Str)`. It gets a `Bool` on success and passes the original `Str` error to its exit guard on failure.

This function looks up the first item. On an empty list, `try` returns
`(Option.none)` from the function. Otherwise, the function wraps the
first item's count in `Option.some`.

```vibra
type Item = {name: Str count: U64}
  visibility @public
endtype

fn firstCount {items: (List Item)} count: (Option U64)
  visibility @public
  do
    let first = try (items 0u64)
    return (Option.some value = first.count)
endfn
```

## Functions, interfaces and iteration

A `fn` is pure. Write required parameters first and defaulted parameters last in one record, then name and type the result. For example, `fn pad {s: U8 width: U8 = 4u8} r: U8 do return width endfn` accepts `(pad 1u8 width = 2u8)`. Write `return void` for a `Void` result. A generic function declares type parameters after its result with `generic {T}` and can constrain them with `where T: Equatable`. The checker infers type arguments at the call. Give the surrounding expression a type when inference needs help. Native code evaluates the callee once, then each written argument in [source order](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-order), with positional arguments before labels. A [call through a function value](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-default) uses that value's defaults for omitted labels. Direct and indirect calls support defaults such as `U8`, `Bool`, `Str`, `Void` and function values. You can use `(Bytes [1u8])` and `(Str ['é'])` as [constant defaults](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-library-constant-default) or in the [error value of a failed invariant](../../conformance/cases/CONTRACT/V2-CONTRACT-library-constant-guard). A [constant byte pattern](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-library-constant-pattern) matches the entire byte sequence. The default itself must also be supported on the native slice. A parameter pattern that takes a tuple or record apart runs on the same path as a local `let`. [Labelled U8 call](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-labelled-u8), [omitted U8 default](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-default-u8-omitted), [supplied U8 default](../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-default-u8-supplied), [tuple parameter](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-param-tuple), [reverse-written record parameter](../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-param-record-reverse).

Named functions can be used as values. A `lambda` can capture names in scope. A captured value stays valid after the function that made the anonymous function returns, and the callee of a call through a value is evaluated once, before its arguments. See the [captured value](../../conformance/cases/RUNTIME/V2-RUNTIME-closure-outlives-generic-creator/main.vib). A `lambda` can declare type parameters of its own, using `generic {T}` after the result type. Bound by `let`, it stays generic and each call fixes its type arguments. Anywhere else the expected type fixes them. A call that fixes none is `@type.ambiguousInference`. Inside a generic function it also keeps that function's type arguments, on the interpreter and in native code alike. See the [generic anonymous function](../../conformance/cases/TYPE-GENERIC/V2-TYPE-GENERIC-anonymous-creator-and-use/main.vib). An interface names operations that different types can implement. A nested `impl` supplies those operations, and a bound lets generic code use them. Use calls on the interface owner, such as `(Equatable.equal a b)`, or dispatch through an interface value where the type permits it. See the standard library for actual interfaces, implementations, and bounds. [Type system](../spec/02-type-system.md), [standard library manifest](../../stdlib/manifest.vibon)

A value given where an interface value type such as `Any` is expected becomes an interface value that remembers the type it holds. In the [list example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-any-list-held-types/main.vib), the native test harness returns a `U8` and a tuple held as `Any` in one list, each shown with its own type. It does this when the held type has no type parameter left open.

Repeat a pure operation with recursion or `Iter.fold`. A tail-recursive helper carries the next state in its arguments. A fold starts with the seed and calls the function once per item from left to right, passing the accumulator first. In [this example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-fold-order/main.vib), each call multiplies the accumulator by ten and subtracts the item. Starting at 10, the items 2 and 5 give 98 and then 975. An empty input returns the seed. The checked inventory example uses `Iter.fold` to sum item counts, shows a labelled default, and handles an empty list through `try`. [Inventory example](../../crates/vibra-cli/reference/examples/inventory.vib)

A generic function can require an interface. Here `where` lets the body
call `Equatable.equal` for the inferred type `T`. The call
`(same 7u64 8u64)` returns `false`.

```vibra
fn same {left: T right: T} equal: Bool
  generic {T}
  where T: Equatable
  do
    return (Equatable.equal left right)
endfn
```

The receiver dispatch example defines `Printable.render` with a `Self`
parameter. Both `User` and `Celsius` implement it, so a call to
`(Printable.render value)` selects the implementation for the input type.
An interface can give a member a body. Every implementation inherits that
body and must supply the members that lack one. Defining an inherited
member again produces `@type.defaultOverride`. In the [scoring example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-default-selected/main.vib),
`Holder.score` calls `Holder.first` and `Holder.weigh`. Its `Item` is
`I32` for a `Box` and `Bool` for a `Flag`. The second argument has its
own type parameter, so it can use the other implementation in the same call.
Omitting `bonus` adds two in either case.

Interfaces can also declare associated types. The standard library's
`Iter` declares `Item`, and its `next` returns an optional pair of that
item and the remaining iterator. The generic constraint
`where T: Ordered where I: (Iter Item = T)` in `compareLexicographic` connects
the iterator's item type to the type whose order the function uses.
`Iter.next` leaves its operand unchanged, so two consumers can start from
the same value. A dictionary gives its `{key value}` tuples in key order.
The native test harness runs `Iter.next` on lists, dictionaries, `Str`,
`Bytes` and `Option` until it returns `(Option.none)`; see the
[independent consumers example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-next-independent/main.vib)
and the
[dictionary example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-next-dict-entries/main.vib).
`Iter.map`, `Iter.filter`, `Iter.skip` and `Iter.take` return an iterator
that asks its source for an item only when it is asked for one itself.
Building one runs no callback, and `Iter.take` stops after its last item, so
a chain over an endless iterator can end. `Iter.filter` runs until it finds
an item it accepts, which an endless source may never give. Native code runs
the same chains. See the
[endless source example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-lazy-adapters/main.vib),
[a take of zero](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-take-zero/main.vib)
and [a callback with a capture](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-iter-adapter-captures/main.vib).
[Receiver dispatch example](../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-receiver-dispatch/main.vib),
[Iter source](../../stdlib/src/std/iter.vib)

Use `vibra reference card` for the built-in names, standard library modules, grammar, and a checked source tour. Use the standard library manifest and its source for module members. [Generated reference](../reference/README.md)
