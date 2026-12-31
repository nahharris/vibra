# Vibra language card

Vibra is a small typed language. A `.vib` file is one module of Vibra
source. Every list on this card is printed from the toolchain's own tables,
and every code block is a checked example the toolchain accepts.

## Shape

A positional form ends after its operands. Forms with clauses or bodies
close with `end` followed by the opener. For example, `use @std.io`
needs no closer and `use @std.io as streams enduse` needs one.

Constructs: {{constructs}}

Inside a declaration, a section is a keyword followed by its operand. The
body section `do` comes last. These are the section keywords, in the
canonical order:

Sections: {{list:sections}}

The table lists the allowed clauses for each declaration. The anonymous
forms are `lambda` and `procLambda`. Some clauses are reserved for the
standard library.

{{admissibleSections}}

A file declares no module: its path names it. A file holds `use` forms
and declarations and nothing else, so a first line such as a module header
is no form.

Write prefix calls without commas. Parentheses always apply a callee.
Whitespace separates tokens; line breaks and
indentation never change meaning. `//` starts a comment that runs to the
end of the line.

| Token | Only use |
| --- | --- |
| `( )` | application: `(f a b)`, `(Item name = "x" count = 1u64)`, `(List I32)` |
| `{ }` | tuples, records, parameter lists, effect rows |
| `[ ]` | lists and dicts |
| `:` | introduces a type or a bound |
| `=` | supplies a value or the definition of a type |

Names are ASCII letters and digits. Types are written in PascalCase and
every other name in camelCase. No declaration or binding may reuse a name
that is already visible: there is no shadowing. These words are reserved
and name nothing:

Reserved words: {{list:reservedWords}}

## Values and types

- Write each integer literal with its type: `7i32`, `-3i32`, `0u64`.
  `I32.add`, `I32.sub`, and `I32.mul`, and the same members of every
  integer type, saturate at the type's bounds.
- `"text"` is a `Str`. `true` and `false` are the `Bool` values. `void`
  is the one value of `Void`.
- `(Option T)` is `(Option.some value = x)` or `(Option.none)`.
  `(Result T E)` is `(Result.ok value = x)` or `(Result.err error = e)`.
- A tuple `{1i32 "a"}` has the type `{I32 Str}`. A record
  `{name = "a" count = 1u64}` has the type `{name: Str count: U64}`.
- A list `[1i32 2i32]` has the type `(List I32)`; a dict `["a" = 1i32]` has
  the type `(Dict Str I32)`. `[]` and `[=]` are empty and need an expected
  type.
- `value.field` reads a field of a record. A list or dict applied to a key
  is a lookup and returns an `Option`: `(items 0u64)`, `(table "a")`.
- A type expression that begins with a reserved type head is read by that
  head's own form, never as a name.

Type heads: {{list:typeHeads}}

## Declarations

A module is a sequence of `use` forms followed by declarations of every
kind of the table of sections but three: an `impl` is written only
inside the `type` or `interface` it belongs to, and `anonFn` and
`anonProc` are expressions. A declaration is private to its module unless
it has `visibility @public`. Declarations may refer to each other in any
order.

These names need no import:

Prelude: {{list:prelude}}

Every other name is imported, one declaration per `use`, under its last
name: `use @std.fs.RelativePath`. The modules of the standard
library are:

Modules: {{list:modules}}

{{example:imports.vib}}

- `type Celsius = I32` declares a wrapper, built
  `(Celsius 21i32)`.
- `type Item = {name: Str count: U64}` declares a record type,
  built `(Item name = "a" count = 1u64)`.
- A variant type lists its cases, each optionally with fields:
  `type Stock = enum {empty: {} low: {remaining: U64}}`, built
  `(Stock.empty)` and `(Stock.low remaining = 2u64)`.

Construction uses labels exactly when the shape has field names.

A `fn` is pure. List required parameters before optional labels in one
record. For example, `fn pick {x: I32 fallback: I32 = 0i32} r: I32 do return x endfn`
accepts `(pick 1i32)` and `(pick 1i32 fallback = 2i32)`. Use `{}` for no inputs.
Only `ensures` sees the result name. Return `void` for a `Void` result.
Declare type parameters after the result with `generic {T}` and constrain a
parameter with `where T: Ordered`. Calls infer type arguments.

With `step: I32` in scope, `lambda {x: I32} y: I32 do return (I32.add x step) endlambda`
captures it. The function has type `(Fn {I32} I32)`. A named function is a value by its name.

There are no loops and no assignment: repeat with recursion or with the
`Iter` functions. There is no method syntax: a call names the owner, as in
`(Str.length text)`, never `(text.length)`.

A module value is `let name: Type = expression`. Its type is
written, its expression is pure, and when that expression is a constant the
name can be used as a constant pattern.

## Statements

A body is a sequence of statements; a statement is a `let` or an
expression. An expression statement must have the type `Void`, or never
complete, like `return`. To discard any other value, bind it to `_`:
`let _ = (f x)`.

### let

`let pattern = expression` evaluates the expression once and binds
the names of the pattern. The names are visible after the binding until the
end of the enclosing body. A written type fixes the expected type, as in
`let count: U64 = 0u64`.

A refutable pattern needs `otherwise` followed by a fallback that leaves
the body, usually with `return`. Close that binding with `endlet`.

{{example:bindings.vib}}

### if, match, block

{{example:branches.vib}}

`if`, `match`, and `block ... endblock` are expressions: the value is that of
the last expression of the branch that ran. When the value is used, an `if`
needs an `else` and every branch must have the same type. `match subject
case pattern do body endcase ... endmatch` runs the first arm whose pattern matches,
and its arms must cover every value. A `when` guard follows the pattern. If false, matching continues. Only unguarded arms count toward coverage.

### Patterns

`_` matches anything and binds nothing. A plain name binds the value,
except a name of a module value whose expression is a constant, which
matches that value. Literals match themselves. `(Owner.case field = p)` and
`(Item name = p)` match by field name; omitted fields are ignored.
`(Celsius p)` matches a wrapper. `{p q}` matches a tuple and only a tuple.
A record is matched by its field names, `{first = f second = s}`, never by a
tuple pattern. `[p q]` matches a list of exactly two items. A pattern binds
each name at most once.

{{example:patterns.vib}}

### return and try

`return expression` leaves the enclosing function. `try expression` gives
the payload of `Option.some` or `Result.ok`; on `none` or `err` it returns
that `none` or `err` from the enclosing function, whose result must be an
`Option`, or a `Result` with the same error type. These reserved words are
ordinary tokens of an expression:

Expression words: {{list:expressionWords}}

## Comparisons and Booleans

`(Equatable.equal a b)`, `(Ordered.less a b)`, `(Ordered.lessOrEqual a b)`,
`(Ordered.greater a b)`, and `(Ordered.greaterOrEqual a b)` return a `Bool`.
`(Bool.not x)`, `(Bool.and x y)`, and `(Bool.or x y)` evaluate every operand.

## Guards

`requires C` states a condition on the parameters, `ensures C` a condition
on the result name, and `invariant p` on a type a condition on its
representation, where `p` is a function of the representation that returns
a `Bool`.

A guard without `else` is a proof the checker must find at compile time;
nothing is checked when the program runs. A `requires` is proved at each
call, an `ensures` at each `return`, and a `invariant` at each construction.
The checker proves a condition only from: constants; the `invariant` of a value
of that type; being inside the `if` branch or `match` arm that tested the
same function on the same values; renaming and argument substitution;
`Bool.and`; simple integer comparison facts; and the `ensures` of a called
function whose `requires` was proved. A condition it refutes is
`@contract.refuted` and one it cannot prove is `@contract.unproved`; both
reject the program.

A guard with `else` states what happens when it is false.
`requires C else v endrequires`: when `C` is false, `v` is returned and the body is
skipped. `ensures C else v endensures`: when the returned value fails `C`, `v` is
returned instead. `invariant p else e endinvariant`: construction returns
`(Result.err error = e)` when `p` fails, and the constructor's result type is
a `Result` of the type and the type of `e`, which must be a constant.

A condition may use only parameters, constants, constructions, field reads,
`if` and `match`, comparisons, `Bool` operations, and calls of functions
that are not recursive and are built the same way. A function whose
`requires` has no `else` can be used as a function value only where its
parameter types prove the condition.

## Procedures, plans, and grants

A `proc` is a procedure that may perform operations. Its section
`performs {Name ...}` lists the operation interfaces it may use, directly
or through what it awaits. A `fn` performs nothing.

Applying a `proc` builds a plan and runs nothing. `await plan` runs it and
is valid only inside a `proc`, named or anonymous, or a `test`; elsewhere it
is `@effect.invalidAwait`. Each `await` runs the plan again. A plan has the
type `(Intent R {Name ...})` and a procedure value the type
`(Proc {Params} R {Name ...})`. A `fn` may build and return a plan but
cannot run it.

{{example:awaits.vib}}

Authority to perform an operation is a grant value, such as a
`DirReadText`, which a procedure receives as a parameter; a program cannot
create one. `(Option DirReadText)` is an optional grant: `(Option.none)`
means the authority is absent. An operation is a member applied to its
grant, `await (DirReadText.read reader at)`, and its failures are `Result`
values.

A section whose operand is a tag takes one tag of its closed set:

{{tagSets}}

## Example

{{example:inventory.vib}}
