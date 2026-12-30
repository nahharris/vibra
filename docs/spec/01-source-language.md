# Vibra source language

Status: normative target
Implementation status: the [feature map](../manual/features.md) records
the implemented source forms and links to cases for them.
Only a small subset of it (declaration keywords, typed
closers, application, `if`, `match`, `let`, `return`) has been exercised in a
model-writing pilot; nothing here is claimed to be measured beyond that.

## Design of the surface

The M4 grammar below defines the single target spelling for every chapter.
The [feature map](../manual/features.md) tracks the cutover. Earlier surface
examples in semantic descriptions are explanatory only and MUST NOT be
accepted as aliases.

A built-in form consumes fixed operands, then its own clauses and body.
A declaration with only fixed operands ends immediately. With a clause or
body it MUST end with `end` followed by its exact opener, as one word.
A default inside a parameter vector belongs to that operand. A body
introduced by `do` ends at the owning closer or branch boundary.

| Token | Meaning |
| --- | --- |
| `( )` | Prefix application of a callee, constructor, pattern or type |
| `{ }` | Products, input vectors, enum alternatives and effect rows |
| `[ ]` | Lists and dictionaries |
| `:` | A type on a value or a bound on a type |
| `=` | Supplies a value, subpattern or type in its enclosing form |

No assignment expression, mutation, commas, semicolons, infix operators
or grouping parentheses exist. Arithmetic uses ordinary named calls.
Line breaks and indentation never decide ownership.

## Lexical structure

A `.vib` file is UTF-8. A byte-order mark, an invalid UTF-8 sequence, or a NUL
is `@syntax.invalidEncoding`. A byte-order mark is U+FEFF at offset 0;
anywhere else U+FEFF is an ordinary scalar, which outside a literal or a
comment starts no token. Whitespace is space, tab, CR, and LF.
`//` starts a comment that runs to the end of the line. There is no block
comment.

```ebnf
identifier  = letter, { letter | digit } ;
letter      = "A"…"Z" | "a"…"z" ;
digit       = "0"…"9" ;
atom        = "@", atom-part, { ".", atom-part } ;
word        = letter, { letter | digit } ;
atom-part   = word | string | "(", data, ")" ;
discard     = "_" ;
void        = "void" ;
integer     = [ "-" ], digits, [ integer-suffix ] ;
float       = [ "-" ],
              ( digits, ".", digits, [ exponent ], [ float-suffix ]
              | digits, exponent, [ float-suffix ]
              | digits, float-suffix ) ;
integer-suffix = "i8" | "i16" | "i32" | "i64"
               | "u8" | "u16" | "u32" | "u64" ;
float-suffix   = "f32" | "f64" ;
exponent    = ( "e" | "E" ), [ "+" | "-" ], digits ;
digits      = digit, { digit } ;
string      = '"', { string-char | escape }, '"' ;
doc-string  = '"""', ? any text not containing '"""' ?, '"""' ;
character   = "'", ( char-scalar | escape | "\'" ), "'" ;
escape      = "\\" | '\"' | "\n" | "\r" | "\t"
            | "\u{", hex, { hex }, "}" ;
```

`data` is the value production of
[chapter 04](04-programs-and-packages.md#decoded-values-and-canonical-bytes).

### Identifiers

An identifier starts with an ASCII letter and continues with ASCII letters and
digits. Hyphens, underscores, `?`, and `!` are not identifier characters. An
identifier that fails this production is `@syntax.invalidName` over the whole
token, and that is its only diagnostic: the token is not also reported as
`@syntax.invalidForm` where the grammar admits no identifier.

Two adjacent tokens of the classes identifier, reserved word, number, atom,
string, character, and doc string MUST be separated by whitespace, a bracket,
or `:`. Two such tokens with nothing between them, as in `"a"b` or
`1u8"x"`, are `@syntax.missingSeparator` at a zero-width span where the
second token starts; both tokens are kept. `-` directly before a digit is
part of the numeric token and never needs separation.

Casing is a convention, never a parse rule. Types, interfaces, and type
parameters are written in PascalCase; every other name, including a variant
case, is written in camelCase. An associated type is written like a type, and an
`as` name like its target. The convention reads the first letter only: upper
case for PascalCase, lower case for camelCase. `vibra check` reports a name that
departs from the convention as the style diagnostic `@style.casing`; the
program's meaning does not change. No rule in any chapter depends on the case of
a name.

### Reserved words

The following words are reserved. None can be declared or bound, and each is
recognized before the identifier production.

```text
await block case do else elseif endblock endcase endensures endfn endif
endimpl endinterface endinvariant endlambda endlet endmatch endproc
endprocLambda endrequires endtest endtype enduse enum fn if impl interface
lambda let match otherwise proc procLambda return test try type use void
```

Clause words such as `when`, `where`, `as`, `generic`, `invariant` and
`performs` are identifiers. Recognize one as a marker only at its
production boundary after completing the preceding operand. In
`case when when (Ordered.greater when 0i32) do return when endcase`
the first occurrence binds, the second introduces a guard and the last
two read the binding. `otherwise` is reserved because it can follow an
otherwise complete binding in statement position.

A reserved word where the grammar requires an identifier is recovered: the
parser takes the word as the identifier and reports it. In a declaration or
binder position (a declaration name, a type parameter, a pattern binder, an
import name) the report is `@name.reservedDeclaration` at the word. In a
label position (a labelled parameter, a record or case field, a labelled
argument, a record literal or pattern field, a type-application label) it is
`@name.reservedLabel` at the word. The recovered name still binds or labels
for the rest of its scope so that the error does not cascade. The closer of
the construct being read is never taken as the identifier: in
`use @a as enduse` the name is missing, while `use @a as endfn enduse`
recovers the name `endfn`.

The names of the prelude (the [type chapter](02-type-system.md#the-prelude)
lists them, for example `Bool`, `Option`, `true`, `false`) are ordinary
identifiers to the lexer and are reserved by resolution. A type, interface,
type parameter, or pattern binder spelled as one is
`@name.reservedDeclaration` at the name; a module value, `fn`, `proc`, or
import spelled as one is `@name.reservedValueSpelling` at the name. Either
still binds for the rest of its scope so that the error does not cascade.
The reservations apply to the modules of user packages: the embedded
standard library introduces the prelude names, so its declarations and
imports are not reserved.

### Atoms

An atom is `@` followed by one or more dot-separated parts. A part is a
**word** (an ASCII letter, then ASCII letters and digits; a reserved word is
a word here), a **string** literal, or one literal **value** of the data
grammar in parentheses (a number, an atom, a record, a list, a dict; never an
identifier and never an expression). The three kinds of part are distinct:
`@a.b` and `@a."b"` are different atoms. Two atoms are equal when their parts
are equal in order, a word to a word by its text, a string to a string by its
value, a value to a value by the equality of its canonical form; an atom
therefore has one canonical text. A part has one spelling, decided by its
kind: a string is written as a string literal and never in parentheses, so
`@a.("b")` is `@syntax.invalidName`, as `@a.` and `@1` are; white space inside
the parentheses is layout the formatter removes; a part's value counts toward
the source nesting limit, one level for the part. A `(` opens a part only
directly after `@` or after `.`: `@thing(0)` is the atom `@thing` followed by
a missing separator at `(`. Atoms are written in
camelCase like every other value name, the registered tags of the toolchain
included: `@runtime.invalidHostValue`, `@auditTrace.v1`. An `@` directly
followed by a letter, a digit, `_`, `"`, or `(` starts an atom; one that fails
the production is `@syntax.invalidName` over the whole atom. Any other `@`
starts no token.

An atom is an ordinary value. What an atom means depends on the grammar
position it is written in:

- The locator of an `use` is an entity reference. Its path is matched
  against actual entity names with exact case; a part that is a string or a
  value names no entity.
- The operand of a `visibility`, `representation`, `role`, or `external`
  section is a tag. It MUST be a member of that section's closed tag set,
  and it names no declaration.
- Anywhere else an atom is a value. `@std.io` in an expression loads and
  calls nothing.

Effect rows do not use atoms; they contain names resolved through the
module's imports.

### Literals

Integers are signed decimal. A float contains a decimal point, an exponent, or
a float suffix. An adjacent suffix is part of the token and fixes the
literal's exact type: `1u8`, `25i32`, `2.5f64`, `2f64`. An unsuffixed literal
takes its type from its expression context. An unknown suffix, an integer
suffix on a float body, or trailing token text is
`@syntax.invalidNumericLiteral`. Range is checked by the type checker, not
the lexer: `-1u8` is one `U8` literal and is `@type.numericOutOfRange` at
the literal, as is an unsuffixed literal that does not fit its expected
type. There are no numeric separators and no non-decimal bases. `-`
immediately followed by a digit starts a numeric token; `-` has no other
use.

A string is double quoted and supports `\"`, `\\`, `\n`, `\r`, `\t`, and
`\u{HEX}` with one to six hexadecimal digits naming one Unicode scalar; a
surrogate or a value above U+10FFFF is rejected. A terminated string with an
unsupported or malformed escape is `@syntax.invalidStringLiteral` over the
whole token. A string that reaches the end of the file unterminated is
`@syntax.unmatchedDelimiter`, is recovered, and keeps its bytes; it does not
also report the first diagnostic. A string may span lines; its interior bytes,
including CR and CRLF, are kept as written. There is no interpolation and no
raw string.

A doc string is delimited by `"""`. It processes no escapes. If the text after
the opening delimiter starts with a line break, that break is removed; the
line break and indentation before the closing delimiter are removed; and the
longest whitespace prefix common to all non-blank lines is removed from each
line. A doc string is valid only as the operand of a `doc` section; elsewhere
it is `@syntax.invalidForm`. A doc string that reaches the end of the file
unterminated is `@syntax.unmatchedDelimiter` and nothing else.

A character literal is single quoted and denotes exactly one Unicode scalar:
one scalar written directly, or one string escape, or `\'`. An empty literal,
one holding more than one scalar, or a surrogate is
`@syntax.invalidCharacterLiteral`. A character literal never spans lines:
one with no closing quote before the line break or the end of the file is
`@syntax.invalidCharacterLiteral` over its text up to that point.

`void` is the single value of the type `Void`. `_` is the discard: in a binder
or pattern position it matches anything and binds nothing, it may repeat, and
it is rejected in every other position.

There is no boolean literal. `true` and `false` are the two public values the
standard `Bool` type's module declares, and they belong to the prelude.

## Grammar

```ebnf
module      = { use }, { top }, EOF ;
top         = type-decl | interface-decl | fn-decl | proc-decl | module-let | test ;
use         = "use", atom, [ "as", identifier, "enduse" ] ;
type-decl   = "type", identifier, "=", type-body, type-tail ;
type-body   = "(", "Intrinsic", atom, ")" | type-expr ;
type-tail   = [ { type-clause }, [ "do", { member | impl } ], "endtype" ] ;
type-clause = generic | where | invariant | role | visibility | representation | doc ;
member      = fn-decl | proc-decl ;
interface-decl = "interface", identifier,
                 [ { generic | where | role | visibility | doc },
                   [ "do", { member | impl | assoc-type | required } ], "endinterface" ] ;
assoc-type  = "type", identifier ;
required    = "let", identifier, ":", type-expr ;
impl        = "impl", type-expr, [ "do", { member | assoc-choice | constant }, "endimpl" ] ;
assoc-choice = "type", identifier, "=", type-expr ;
constant    = required, "=", expr ;
fn-decl     = "fn", identifier, signature, [ { fn-clause }, [ "do", body ], "endfn" ] ;
proc-decl   = "proc", identifier, signature, [ { proc-clause }, [ "do", body ], "endproc" ] ;
fn-clause   = generic | where | requires | ensures | visibility | external | symbol | native | doc ;
proc-clause = generic | where | requires | ensures | performs | visibility | external | symbol | doc ;
signature   = params, identifier, ":", type-expr ;
params      = "{", { pattern, ":", type-expr }, { identifier, ":", type-expr, "=", expr }, "}" ;
generic     = "generic", "{", identifier, { identifier }, "}" ;
where       = "where", identifier, ":", type-expr ;
requires    = "requires", expr, [ "else", expr, "endrequires" ] ;
ensures     = "ensures", expr, [ "else", expr, "endensures" ] ;
invariant   = "invariant", expr, [ "else", expr, "endinvariant" ] ;
performs    = "performs", row ;
row         = "{", { path }, "}" ;
visibility  = "visibility", atom ;
representation = "representation", atom ;
role        = "role", atom ;
external    = "external", atom ;
symbol      = "symbol", string ;
native      = "native", string ;
doc         = "doc", doc-string ;
module-let  = constant, [ ( visibility | doc ), { visibility | doc }, "endlet" ] ;
test        = "test", string, params, [ performs ], "do", body, "endtest" ;
body        = { let | expr } ;
let         = "let", pattern, [ ":", type-expr ], "=", expr, [ "otherwise", body, "endlet" ] ;
expr        = "return", expr | unary ;
unary       = "try", unary | "await", unary | primary, { ".", identifier } ;
primary     = literal | identifier | atom | application | constant-ref
            | "{", { expr }, "}" | "{", field, { field }, "}"
            | "[", { expr }, "]" | "[", entry, { entry }, "]" | "[", "=", "]"
            | if | match | "block", body, "endblock" | anon-fn | anon-proc ;
application = "(", ( expr | ".", identifier ), { expr }, { field }, ")" ;
constant-ref = identifier, ".", "(", identifier, type-expr, { type-expr }, ")", ".", identifier ;
field       = identifier, "=", expr ;
entry       = expr, "=", expr ;
literal     = string | character | integer | float | void ;
if          = "if", expr, "do", body, { "elseif", expr, "do", body }, [ "else", body ], "endif" ;
match       = "match", expr, arm, { arm }, "endmatch" ;
arm         = "case", pattern, [ "when", expr ], "do", body, "endcase" ;
anon-fn     = "lambda", signature, { generic | where | requires | ensures }, "do", body, "endlambda" ;
anon-proc   = "procLambda", signature, { generic | where | requires | ensures | performs }, "do", body, "endprocLambda" ;
pattern     = discard | string | character | integer | atom | path
            | "(", ( path | ".", identifier ), ( { pattern } | named-patterns ), ")"
            | "{", ( { pattern } | named-patterns ), "}" | "[", { pattern }, "]" ;
named-patterns = identifier, "=", pattern, { identifier, "=", pattern } ;
type-expr   = path | atom | "{", { type-expr }, "}" | record-type
            | "enum", record-type
            | "(", path, ( type-expr, { type-expr }, { choice } | choice, { choice } ), ")"
            | "(", "Fn", inputs, type-expr, ")"
            | "(", "Proc", inputs, type-expr, [ row ], ")"
            | "(", "Intent", type-expr, [ row ], ")" ;
choice      = identifier, "=", type-expr ;
record-type = "{", identifier, ":", type-expr, { identifier, ":", type-expr }, "}" ;
inputs      = "{", { type-expr }, { identifier, ":", type-expr }, "}" ;
path        = identifier, { ".", identifier } ;
```

An optional tail MUST contain at least one clause or a `do` body before
its closer. A bare closer is `@syntax.invalidForm`. A required closer
missing or mismatched is `@syntax.unmatchedDelimiter` at the innermost
owner. A missing operand is `@syntax.invalidForm` on the smallest enclosing
form. A duplicate singleton is `@syntax.duplicateSection` on the later
marker. An inapplicable clause is `@syntax.invalidSection` there. Only
`requires` and `where` repeat in callable headers. Require distinct
parameters for bounds. Only `proc`, `procLambda` and `test` admit `performs`.
`native` is limited to named functions. A bodyless signature is legal only
as an interface requirement or an authorized external definition.

The head of an application MUST be present. `(f)` calls a nullary
callee. `f` alone supplies the value. `((choose c) x)` calls a returned
callee. A word or closing delimiter immediately followed by `(` requires
a separator at the opening parenthesis (`@syntax.missingSeparator`).
Atom parts are lexed within their atom. A path followed by `.(` in
a constant reference consumes a type application, never a runtime call.
`Fn`, `Proc`, `Intent` and `Intrinsic` retain their reserved type roles.

Use the next significant token after a name to recognize an assignment.
The first complete collection item determines the shape. Mixed shapes
are `@syntax.invalidForm`. Constructor patterns use either all labelled
or all positional slots. Required parameters precede constant defaults.
A defaulted parameter MUST have a simple name. A call supplies overrides
by name after the required inputs. Evaluate the head and supplied operands
once in written order. Preserve the order of runtime checks and match arms.
Every `use` precedes other declarations. Clause order never changes the
scope of an explicit generic parameter.

## Declarations

Vibra has exactly seven top-level forms: `use`, `type`, `interface`, `fn`,
`proc`, `let`, and `test`. There is no module declaration, no top-level
`impl`, and no local named declaration: a `type`, `interface`, named `fn`,
named `proc`, or `test` inside a body is `@syntax.invalidForm`.

All declarations of a module share one flat scope. A declaration may be
referenced before it is written. No declaration or binder may shadow a visible
name, a type parameter included.

Every declaration is private to its module unless it contains
`visibility @public`. `@public` and `@private` are the only visibility values.
The members of an [`interface`](#interface) and an [`impl`](#impl) take their
access from the interface. The
[programs chapter](04-programs-and-packages.md#modules-and-imports) defines
where access is applied.

```vibra
use @std.io

type UserId = U64
  visibility @public
endtype

let defaultRetries: U8 = 3u8

fn greet {name: Str} greeting: Str
  visibility @public
  do
    return (Str.concat "hello, " name)
endfn
```

### `use`

`use @path` imports one module or one public declaration of a module
under a local name. The name is the path's last part, or the identifier
after `as`: `use @billing.cents as money enduse`. Only an alias requires `enduse`. The
[programs chapter](04-programs-and-packages.md#modules-and-imports) defines
resolution; because no module path part and no declaration name is a
reserved word, the default name is always a valid identifier, and `as` only
ever renames. Two imports that produce the same name, or an import whose
name is a declaration of the module, are `@name.redeclaration`. An import
whose name is a prelude name is `@name.reservedValueSpelling`. The
formatter and the import organizer keep a written `as`.

### `type`

`type Name = TypeExpr` creates a nominal type with that representation.
A written tuple or record gives a declared tuple or record. A written
`enum` gives a nominal choice. Other representations create wrappers.
A `generic` clause declares parameters throughout the header and body.
A parameter without a `where` bound has bound `Any`. A type can have one
`invariant`. `representation` controls construction and decomposition.
The `do` member list accepts static callables and implementations.
Members default to private. Cases and fields have the type's access.
`(Intrinsic @name)` and `role` are restricted to the embedded library.

```vibra
type Celsius = F64

type User = {name: Str id: UserId}
  visibility @public
endtype

type Lookup = enum {found: {value: T} missing: {}}
  generic {T}
endtype
```

### `interface`

An interface declares member signatures. A member without `do` is abstract; a
member with `do` is a default, and its body is checked like any other
callable body, so an empty one is `@type.missingReturn`. A nested
`type Name`, with no body, declares an associated type, which each
implementation chooses; it is a member of the interface, and the
[type chapter](02-type-system.md#associated-types) defines it. A member is
part of the interface and has its access; a `visibility` section on a member
is `@syntax.invalidSection`. An interface whose members include a `proc` is
an operation interface, which the [effects chapter](03-effects.md) defines.
When an interface is checked, the
written result type of each member may place `Self` only where the
[type chapter](02-type-system.md#interfaces) allows; any other position is
`@type.unsupportedSelfPosition`.

```vibra
interface Printable
  visibility @public
  do
    fn render {value: Self} text: Str
endinterface
```

### `impl`

`impl` is valid only as a direct child of the `type` that owns the type, where
its operand names the interface, or of the `interface` that owns the
interface, where its operand names the type. The parent supplies the other
half of the pair.

```vibra
type User = {name: Str id: UserId}
  do
    fn nameLength {user: Self} length: U64
      do
        return (Str.length user.name)
    endfn
    impl Printable
      do
        fn render {value: Self} text: Str
          do
            return value.name
        endfn
    endimpl
endtype
```

A member of an `impl` has the access of the interface member it implements;
a `visibility` section on one is `@syntax.invalidSection`. A callable member
of an `impl` MUST have a body, or be an external declaration, and MUST match
its contract under the
[substitution](02-type-system.md#substitution) the type chapter defines. A
`type Name = T` inside an `impl` chooses the associated type `Name`
and has no body. The operand of `impl` is positional: a label in it, as in
`impl (Iter Item = U8)`, is `@type.typeArgumentMismatch` at the label. The
type chapter defines completeness, overlap, and ownership.

### `fn` and `proc`

A `fn` is a pure function. A `proc` is a procedure that may perform
operations; its `performs` section is its closed effect ceiling, and an
omitted `performs` is the empty row. The ceiling is never inferred. The
effects chapter defines rows, plans, and `await`.

A `fn` or `proc` has a body unless it is an abstract member of an
`interface` or an [external definition](#external-definitions). Any other
`fn` or `proc` written without `do` is `@syntax.invalidForm` at its signature.

The input vector begins with the required positional parameters as `Pattern: Type` entries;
a bare name is the simplest pattern. Every parameter pattern MUST be
irrefutable for its written type. The entries are positional: the names a
pattern binds are local to the callable and are not argument labels.

Optional parameters follow as `name: Type = default`. Each has a
real local name, which is part of the call contract, and a default that MUST
be a constant expression; a default that is not is `@type.notConstant`. The
type chapter defines constant expressions. A default sees no parameter: a
parameter's name in it is `@name.unknownSymbol`.

`name: Type` following the vector declares the result type and a result name. The result
name is visible only in the `ensures` section of the same declaration, in both
the predicate and its `else` consequence. It is not visible in `requires` or
in the body. It is a binder whether or not `ensures` is written, in a scope
of its own that sees the parameters, so `{r: I32} r: I32` is
`@name.redeclaration`.

`requires`, `ensures`, and `invariant` are **guards**. The
[type chapter](02-type-system.md#guards) defines them: a guard without `else`
is an obligation the checker MUST discharge statically, and a guard with
`else` states the value produced when the guard is false. No guard traps.

```vibra
fn validate {known: Bool enabled: Bool = true} status: Str
  requires known else "unknown" endrequires
  requires enabled else "disabled" endrequires
  do
    return "ok"
endfn
```

An anonymous `lambda` or `procLambda` has no name, visibility or doc.
It cannot refer to itself. Its signature begins with the parameter vector.

```vibra
let increment = lambda {value: I32} next: I32 do
  return (I32.add value 1i32)
endlambda
```

There are no variadic parameters. A collection literal or a collection
parameter takes their place.

### Module values

A top-level `let name: Type = expr` declares an immutable module
value. Its name is one identifier, not a pattern; its type is mandatory; it
admits no `otherwise`. Its initializer is pure. A module value is held in memory
and needs no encoding, so its type may be one that has none: an `Intent`
type is accepted, since building a plan is pure, and an operation
interface type is accepted, since a pure initializer can only produce a
model, never a grant. `visibility` and `doc` follow the initializer and require `endlet`. The [runtime chapter](06-runtime.md) defines when the initializer
runs. There is no separate constant form.

### `test`

`test "name" {} do … endtest` takes no inputs. The only other vector
permitted is one name typed `TestWorld`. Any other vector is
`@syntax.invalidForm` at the vector. The checker verifies the type
resolves to `@std.test.TestWorld`. The body has type `Void`, MUST NOT contain a `return` or `try` outside an
anonymous callable, and may `await`. The
[programs chapter](04-programs-and-packages.md#tests) defines discovery and
the test world.

### External definitions

A toolchain-owned declaration binds a signature to a provider. `external` and
`symbol` MUST occur together, and such a declaration MUST omit its body. The
excerpt below is the `addChecked` member of the `I32` declaration in the
embedded `@std.builtin` module, whose
[intrinsic registry](06-runtime.md#compiler-intrinsic-registry) row fixes
the symbol, the owner, and the signature:

```vibra
type I32 = (Intrinsic @i32)
  visibility @public
  do
  fn addChecked {left: Self right: Self} sum: (Result Self ArithmeticError)
    visibility @public
    external @compiler
    symbol "i32.addChecked"
  endfn
endtype
```

`@compiler` selects a compiler intrinsic and is valid only on a `fn`.
`@host` selects a typed host operation and is valid only on a `proc` member
of the operation interface that owns that operation; such a member MUST NOT
write `performs`. `native` names a toolchain native implementation of a `fn`
that keeps its Vibra body. Symbol strings are registry keys and keep their
registered spelling.

A declaration binds a row owned by the declaration's owner: for a member of
a type, the type's wire tag (`(Intrinsic @i32)` owns `i32`) or the role it
plays (`role @str` owns `str`); for a top-level declaration, the last part
of its module path (`@std.assert` owns `assert`). Its name is the member
part of the symbol: `fn addChecked` binds `i32.addChecked`. A conversion row
is bound by the `convert` member of an `impl (From S)` or `impl (TryFrom S)`
nested in its destination type, which is then its owner: `<s>.to<T>` and
`<t>.parse` in `T`, `<t>.toStr` in `Str`, and `dict.fromList` in `Dict`. A
row of another owner is `@external.ownerMismatch` at the symbol, related to
the owner. Another name, another signature, `@compiler` on a `proc`, and
`@host` on a `fn` are `@external.signatureMismatch` at the declaration.

External declarations, `native`, `role`, and `Intrinsic` are accepted only in
the embedded standard-library modules; elsewhere each is
`@syntax.invalidSection`. The operand of `visibility`, `representation`,
`role`, and `external` is one atom of that section's closed tag set; any
other atom is `@syntax.invalidForm` over the section. A `@host` symbol whose
registry owner is not the enclosing interface is `@external.ownerMismatch`.
An external function is applied through its Vibra name with ordinary
application; there is no foreign-call expression and no source-level foreign
function interface.

## Names and paths

A declaration name is always one identifier in its owner's scope. A reference
is a path through owners: `User.nameLength`, `Printable.render`,
`Option.some`, `io.Stdout`. A call names its owner; there is no method-call
sugar, so `user.nameLength()` is not a call of `User.nameLength`.

A dotted name is resolved from the left. If its first identifier is a local
binding or a module value, each later `.name` reads a field of a record or
declared record. Otherwise the longest prefix that names an entity is a path,
and any remaining `.name` parts read fields of its value. Because nothing
shadows, a name is never both. A field read of a value without that field is
`@type.unknownRecordField`. A field is not an entity, so `User.name` reaches
no field of the type `User`: it is `@name.unknownSymbol` at `name`, related
to the type. After a type parameter, an associated type, or the `Self` of an
interface, the remaining parts name members that
[dispatch](02-type-system.md#dispatch) selects, and resolution leaves them
to it; inside a `type`, `Self` is that type and reaches its members.

A module-level `fn` name or a nested member path in expression position
denotes a function value. Constructors, field reads, and lookups are not
function values; a `lambda` wraps one where a function value is
needed.

## Application

`(callee arguments)` applies a callee to its arguments. The checker classifies
the application from the statically resolved callee, and the
[type chapter](02-type-system.md#application) defines the closed set of
applicable kinds: a function or procedure, a constructor, and a collection
lookup. There is no user-defined call operator.

Positional arguments bind to required parameters in order. A labelled argument
`name = expr` binds to the labelled parameter, record field, or case field of
that name. A missing, duplicate, or unknown binding is an error. Labelled
arguments MUST follow all positional ones.

The callee is evaluated once, first. Then every written argument is evaluated
in written order, labelled arguments included. Binding an argument to its slot
never changes that order, and the formatter never reorders arguments.

Construction uses labels exactly when the shape has field names:

```vibra
(User name = "Ada" id = (UserId 1u64))   // declared record: labels
(Option.some value = "x")              // case with fields: labels
(Option.none)                        // case without fields
(Celsius 21.5f64)                     // wrapper: positional
(Pair 1i32 "x")                       // declared tuple: positional
```

Lookup is application of a collection to a key and returns an `Option`:
`(items 0u64)`, `(table key)`, `(text 0u64)`.

## Anonymous products and collections

```vibra
{"Ada" 42u64}                 // tuple value
{name = "Ada" id = 42u64}       // record value
[1i32 2i32 3i32]              // list
["name" = "Ada" "role" = "dev"] // dict
[=]                           // empty dict
```

Tuple and record values may hold values of different types. Every element of
a list has one exact type; the keys of a dict share one exact type and so do
its values. `[]` and `[=]` need an expected type. Entries are evaluated in
written order, and a later duplicate dict key replaces the earlier value.
There is no tuple index operation; a tuple is taken apart by a pattern.

## Bodies and statements

A **body** is a sequence of statements: the body of a `fn`, `proc`, or
`test`, each branch of an `if`, each arm of a `match`, the `otherwise` of a `let`,
and the inside of a `block` expression. Statements are evaluated in order. A statement
is a `let` or an expression.

Each of an `if` branch, a `match` arm, a `block` expression, and a `let` fallback is
its own scope: a binding made in it ends with it. A callable body is one
scope together with its parameters.

An expression statement whose value is not used has type `Void` or
`Never`. The only statement whose value is used is the last one of a
branch, arm, or block whose form's value is used, as
[`if`, `match`, `do`](#if-match-do) defines; every statement of a callable body,
a `test` body, and a `let` fallback, the last one included, has its value
unused. One
whose value is fallible, as the type chapter defines (a `Result` that can
hold an error), is `@type.unhandledFallible`. Any other value is
`@type.mismatch` at the statement, such as a plan whose `await` was
forgotten: applying a `proc` only builds the plan. `let _ = (risky)`
discards a value explicitly.

### `let`

```vibra
let total = (I32.add a b)
let count: U64 = 0u64
let {name = n id = i} = user
let (Option.some value = head) = (items 0u64) otherwise
  return 0i32
endlet
```

`let pattern = expr` evaluates `expr` once and binds the pattern's
names. The names become visible after the binding and stay visible to the end of
the directly enclosing body. They are not visible in `expr` or in the
fallback. `endlet` ends the declaration statement; it is not a scope around
the uses of the names.

A written `: Type` is the expected type of the initializer: it fixes
inference and is one of the places where a widening may occur. Without it, the
type is inferred from the initializer alone, never from later uses.

One `let` holds one pattern. Without `otherwise` the pattern MUST be irrefutable.
With `otherwise` the pattern MUST be refutable, and an irrefutable pattern with
`otherwise` is `@pattern.irrefutableLetElse`. When the value does not match, the
fallback body runs; every path through it MUST leave, so it has type `Never`.

A `let` is a statement and has no value. It cannot appear where an expression
is required; `block … endblock` supplies a place for one.

### `return`, `try`, `await`

`return expr` leaves the innermost enclosing `fn`, `proc`, `lambda` or
`procLambda` with the value of `expr`, checked at that callable's result type.
It has type `Never`. A callable whose result type is `Void` writes
`return void`.

Every path through a callable body that completes normally MUST end in
`return`; a body that can run off its end is `@type.missingReturn`. A path
of type `Never` needs no `return`. There is no implicit result expression at
the end of a callable body. A `return` in a module-value initializer, or in a
`test` body outside an anonymous callable, is `@type.invalidReturn`.

`try expr` propagates the absence of an `Option` or the error of a `Result`
out of the enclosing callable, and otherwise yields the payload. The type
chapter defines it.

`await expr` runs a plan. It is valid only inside a `proc`, named or
anonymous, or a `test`; elsewhere it is `@effect.invalidAwait`. The
effects chapter defines it.

### `if`, `match`, `do`

```vibra
if (Ordered.less a b) do
  return a
else
  return b
endif

let label = if ready do "go" else "wait" endif

match value
  case (Option.some value = text) do return (Str.length text) endcase
  case (Option.none) do return 0u64 endcase
endmatch
```

An `if` tests Bool conditions in source order through each `elseif`.
Only the first true branch runs. Otherwise the `else` branch runs if present.
A `match` evaluates its subject once. Test patterns in order and evaluate
a certified Bool `when` predicate only after its pattern succeeds, with
its bindings visible. False continues to the next arm. Only unguarded
arms count toward coverage. `block body endblock` introduces a scope.

Each of the three is an expression. Its value is the value of the final
expression statement of the body that ran. A body that is empty or ends in a
`let` yields `void`. When the value is used, an `if` MUST have an `else`, and
every branch that completes normally MUST yield the one expected type; a
branch of type `Never` yields nothing and is skipped when branches are
compared. No common supertype, numeric promotion, or union is computed. When
the value is not used, the form is a statement, an `if` may omit `else`, and
each branch MUST have type `Void` or `Never`.

The final expression of a `block`, `if`, or `match` is the value of that form,
never the result of the enclosing callable.

Vibra has no loop, jump, or assignment form. Repetition is recursion or the
standard `Iter` interface. An effectful walk is a recursive `proc` over
`Iter.next`.

## Patterns

Patterns appear in `let`, in parameter vectors, and in `match` arms, with one grammar
and one set of rules.

| Pattern | Matches |
| --- | --- |
| `_` | Anything; binds nothing |
| `name` | See below |
| literal, atom | That value. Float, `void`, and `Never` literals are not patterns |
| `(Owner.tag field = p)`, `(User name = p)` | A case or declared record, by field name; omitted fields are ignored |
| `(Celsius p)`, `(Pair p q)` | A wrapper or declared tuple, positionally, with exact arity |
| `{p q}` | A tuple, with exact arity |
| `{name = p}` | A record, by field name; omitted fields are ignored |
| `[p q]` | A list of exactly that length |

A bare name that resolves to a visible module value whose initializer is a
constant expression is a **constant pattern**: it matches that value and binds
nothing. `true` and `false` are such names. Any other bare name introduces a
binding. A dotted name names a constructor or a constant and never binds. A
name that resolves to a function or to a non-constant module value is neither
and is `@name.redeclaration`. Casing never decides.

A pattern MUST NOT bind one name twice, and a binder MUST NOT shadow a visible
name. Sibling scopes may reuse a name.

There are no rest, alternative, or guarded patterns, and no pattern tests a
run-time type. The type chapter defines irrefutability and coverage.

## Canonical format

`vibra fmt` defines the only canonical representation, unique up to the
spaces and tabs before a comment that ends a line:

- UTF-8, LF line endings, one trailing newline, no trailing whitespace;
- two-space indentation and a limit of 88 columns. Indentation MUST stop
  increasing at 86 spaces so even deeply nested input leaves room for a token;
- one blank line between top-level forms, which keep their written order;
  the imports are already first, as the [grammar](#grammar) requires;
- one space between tokens on a line; none inside `(`, `)`, `{`, `}`, `[`,
  `]`, before `:`, or around `.`; one after `:` and on each side of `=` except in `[=]`; an atom is
  printed as its one canonical text, so no layout and no comment stands
  inside a parenthesised part;
- numeric suffixes, string contents, and name spellings exactly as written;
- a construct on one line when it holds no comment, no nested `let`, and
  fits within the limit; otherwise its opener line, its contents indented one
  step, and its closer on its own line at the opener's indentation;
- preserve member, condition, parameter and argument order. Keep a fixed
  header together where possible. Indent each clause by one step and
  statements another step below `do`. A multiline application keeps
  its head after `(` and puts each argument on a continued line;
- align `elseif` and `else` with `if`. Indent `case` one step below
  `match` and its body another step. Align typed closers with their owners;
- a multiline `let` keeps `=` after its pattern or type. Its fallback
  begins with `otherwise`. Never synthesize a closer on a short form;

- a brace or bracket form on one line when it fits, otherwise one entry per
  line, one step in, with the closing token on its own line;
- arguments in written order, always;
- comments preserved: a comment on a construct's line stays at the end of
  that line after the spaces and tabs written before it, or one space when
  none was written, so comments may be aligned in a column; any other
  comment stays on its own line before the form that follows it. Between
  top-level forms, an own-line comment that follows a form is separated
  from it by one blank line, and a blank line written
  after an own-line comment is kept as one blank line; and
- a document with no form and no comment as the empty text, with no
  newline.

Formatting MUST be idempotent and MUST preserve meaning. It never reorders
anything that is evaluated. If the parser recovered from a syntax error
anywhere in a file, the formatter MUST return the file's bytes unchanged.

## Exclusions

The following are not part of the source language. Each is a deliberate
exclusion; the reason and the condition for revisiting it are recorded in the
roadmap.

- commas, semicolons, infix and prefix operators, grouping parentheses;
- loops, jumps other than `return`, and assignment;
- variadic parameters and variadic calls;
- call-site type arguments: a call whose type arguments its context cannot
  determine is rejected;
- an `as` ascription expression and an `as` narrowing pattern;
- untagged union types;
- tuple index projection;
- selective, relative, string, and wildcard imports, and re-exports;
- local named declarations and method-call sugar;
- string interpolation, raw strings, numeric separators, and non-decimal
  bases;
- rest, alternative, and guarded patterns;
- macros, reader extensions, and any user-defined syntax.

An excluded spelling has no diagnostic of its own; it is whatever the
grammar makes of it. In particular, a `(` where a top-level form or a
statement is expected is `@syntax.invalidForm`, reported once over the
balanced parenthesized form, and `as` anywhere outside a `use` is
`@syntax.invalidForm` at the `as`.
