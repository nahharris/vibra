# Vibra programs and packages

Status: normative target
Implementation status: see the [feature map](../manual/features.md) for
the supported projects, dependencies, targets and native builds.

## VIBON data documents

Vibra Object Notation (VIBON) is the `.vibon` grammar for compiler-owned
persistent data. It is the data subset of Vibra source: the literals, and
the brace and bracket forms that hold them. A VIBON value is written exactly
as the same value is written in a `.vib` file. It has no names, no calls,
and no declarations, so it is parsed and validated and never executed.

The file extension selects the grammar before parsing; contents are never
used to guess. A document presented to the wrong loader is
`@data.invalidExtension` before its contents are read, at offset 0 of that
document, whose source identity the diagnostic carries.

A VIBON document is exactly one value:

```ebnf
data   = string | character | boolean | integer | float | void | atom
       | tuple | record | list | dict ;
tuple  = "{", { data }, "}" ;
record = "{", field, { field }, "}" ;
field  = identifier, "=", data ;
list   = "[", { data }, "]" ;
dict   = "[", entry, { entry }, "]" | "[", "=", "]" ;
entry  = data, "=", data ;
```

Every terminal is spelled as in the
[source language](01-source-language.md#lexical-structure): an atom's parts
are words, strings, or parenthesised values of this grammar, as the source
language defines them, and an atom's canonical text is its one spelling;
literals keep their numeric suffixes, `true` and `false` are the booleans,
and `//` starts a comment. `true` and `false` are the `boolean` production,
and outside a
field name they are the only identifiers the data grammar admits: any other
identifier, a doc string, and an application such as
`(Option.some value = 1i32)` are `@syntax.invalidForm` at the token. An
application is reported once, at its first token: no grammar fault inside
its parentheses is reported, and a lexical fault there still is. A malformed
identifier is `@syntax.invalidName` only. A typed decoder rejects a wrong
shape afterwards, with `@data.invalidShape`. There are no commas. `{}` is
the empty tuple, `[]` the empty list, and `[=]` the empty dict. A field
name is an identifier, so no field of any schema is a reserved word or
contains a hyphen; a reserved word written as a field name is
`@syntax.invalidForm` at the word. A field or an entry with no value after
its `=` is `@syntax.invalidForm` over the name or key and the `=`. A
character that starts no token is `@syntax.invalidForm` at that character.
A document that holds no value, only whitespace and comments or nothing, is
`@syntax.invalidForm` over the whole document. A record's fields are
unique. A later duplicate dict key is an error in VIBON,
`@data.duplicateKey`, where source would let it replace the earlier one.

This is the only VIBON grammar. Every compiler-owned document is written in
it: project and lock files, host worlds, audit traces, build manifests,
conformance snapshots, and canonical value encodings. Their schemas, in this
and the other chapters, are stated as records, lists, and dicts and mean
these forms.

### Schemas

Each compiler-owned format defines a closed record schema and a version
atom, carried in its first field `format`. A schema states, for every field,
its type and whether it is required or optional; for every dict slot, its
key type; and for every number slot, its exact width. There is no null
value: an absent optional field is omitted from the document, and the
[JSON projection](05-tooling.md#machine-contracts) of a document writes
`null` for it. A field map that may be empty is a dict, never a record,
because `{}` is the empty tuple. For the same reason a record whose fields
are all optional has no all-absent spelling: every such schema requires a
present record to hold at least one field, and the enclosing field is
omitted when there is nothing to say. A schema may give an optional field a
default, which the reader supplies when the field is absent, so a document
that omits the field and one that writes the default decode to the same
value.

A reader validates a document in this order, and reports one fault once:

1. lexical and grammatical faults, with the
   [source language](01-source-language.md#lexical-structure)'s codes:
   `@syntax.invalidEncoding`, the literal codes, `@syntax.unmatchedDelimiter`,
   and `@syntax.invalidForm` for a form outside the data grammar;
2. a repeated record field, `@data.duplicateField` at the later field. A
   field name is compared as written, so this needs no schema;
3. format selection: a `format` the reader does not implement is
   `@data.invalidValue` at the `format` field; a reader never guesses or
   upgrades. The selected schema types every slot, each dict's key slot
   included;
4. shape, field by field in schema order: a required field missing, an
   unknown field, a value of the wrong form (a list where a record is
   required, a tuple of the wrong arity), `@data.invalidShape` at the field
   or the value;
5. value: a literal of the right form whose value the slot does not admit,
   `@data.invalidValue` at the value. This covers a number of the wrong
   width or out of range, an unsuffixed number in a slot with no number
   type, an atom outside a closed set, a string that fails a stated
   constraint, and a document whose fields relate wrongly. Dict keys are
   validated here like any other value;
6. a repeated dict key, `@data.duplicateKey` at the later key. Keys are
   compared as decoded values of the key slot's type, so the comparison
   happens only after steps 3 to 5 have typed and accepted them.

A boolean is the literal of a schema slot of boolean type. It is not the
encoding of a `Bool` value: `Bool` is an ordinary declared type, and a
[`@value.v2`](06-runtime.md#values) document writes a `Bool` as its variant
record.

An unsuffixed number is accepted by the grammar and typed by the schema slot
it lands in. A slot with no number type rejects it. In canonical output every
number carries its suffix.

An atom in VIBON is an atom value. A typed schema may declare one slot to be
an entity reference of one stated kind; only that slot is resolved, during
project checking, and the resolved entity MUST exist (`@name.unknownSymbol`
at the slot) and have that kind (`@name.wrongEntityKind` at the slot). No
decoder infers a slot's role from an atom's spelling. Decoding validates
shape and value and never consults the source graph.

### Decoded values and canonical bytes

A document is compared, sorted, and hashed by its **decoded value**, never
by its spelling. A string or character decodes to its scalar sequence, so
`"a"` and `"\u{61}"` are one key; a number decodes to its type and value, so
`1` and `1u8` are one `U8` key once the schema types the slot and `0.0f64`
and `-0.0f64` are two `F64` values; an atom decodes to its parts; a compound
decodes recursively, a record to its set of named fields, with every absent
defaulted field holding its default. Two dict keys are duplicates when their
decoded values are equal under the key type's `Ordered` implementation. A
grammar-only reader, which has no schema, has no steps 3 to 5: it compares
decoded keys with the written suffix as part of a number's value.

**Dict order.** A VIBON dict has one normative order: its entries ascend by
the `Ordered` order of the key slot's type, which is the canonical key order
of the [type chapter](02-type-system.md#dict-keys-equality-and-order). The
keys are compared as typed values, never as text or encoded bytes, so `2u8`
precedes `10u8`. Canonical serialization and every tool that renders or
traverses a decoded dict use this order.

**Opaque data** is data no schema describes: the record of an audit event
of an unknown kind, and everything nested in it. A dict inside opaque data
has no typed key slot, so it has its own rule: each key is serialized to its
canonical bytes, with a number keeping its suffix exactly as written, and
the entries ascend by the unsigned byte order of those key bytes, a shorter
key before a longer one it prefixes. Two such keys are duplicates exactly
when their canonical bytes are equal. A typed slot always keeps the key
type's order; the byte order applies only where no schema types the key.

**Canonical serialization** is defined for a document validated against a
schema. Its output, the document's **canonical bytes**, is fully determined
by the decoded value and the schema, has no comment, and has no layout:

- UTF-8, on one line: the bytes contain no LF and no CR, and end with the
  document's closing token, with no trailing newline;
- exactly one space between two adjacent elements of a compound, and one
  on each side of `=` except in `[=]`. No space inside delimiters;
- a string as the shortest literal: `\"`, `\\`, `\n`, `\r`, and `\t` for
  those scalars, `\u{H}` with the fewest upper-case hexadecimal digits for
  any other scalar below U+0020 and for U+007F, and every other scalar
  written directly; a character likewise, with `\'` for the quote;
- an integer as its minimal decimal digits and its exact suffix; a float as
  the [canonical text](06-runtime.md#floating-point-operations) of the
  runtime chapter and its exact suffix; a boolean slot as `true` or `false`;
  an atom as its parts;
- a record's fields in schema order. An absent optional field is omitted,
  and so is a field whose value equals its schema default, whatever the
  input spelled;
- a record in opaque data with its fields in the order of the UTF-8 bytes
  of their names and nothing omitted, and a number in opaque data with its
  minimal digits and the suffix it was written with, or none;
- a dict's entries in dict order, or in the byte order of opaque data where
  no schema types the key; a list's elements in their order;
- an empty compound as `{}`, `[]`, or `[=]`.

Every identity hash defined over a record covers its canonical bytes. The
hashes of exact input bytes are deliberate exceptions: the
[workspace revision](05-tooling.md#snapshot-claim-and-witness-identity),
the lock's `project` digest, the [content hash](#content-hash) of a file
tree, the artifact identity and the file, launch record and origin table
digests of [build products](#build-products). These cover the bytes as
captured, including the layout and final LF of a manifest file when
hashing it for a [selection](05-tooling.md#selection-records).

A file the toolchain writes for a document with no human author (a lock
file, a build record, a snapshot) is the document's canonical text laid out
by the formatter's layout rules and ended with one LF. Laying out changes
whitespace only, so reading the file and serializing it gives the canonical
bytes again. No hash defined over a canonical record covers the laid-out
file. A hash of exact input bytes does when the file is one of its inputs:
the workspace revision covers the lock file's bytes exactly as they are on
disk, layout included.

The **source-preserving formatter** is a different operation. `vibra fmt`
and the project edits of the [tooling chapter](05-tooling.md#formatting)
keep comments, written spellings, and the written order of dict entries, and
apply only the layout rules, the 88-column limit among them, which belong
to the formatter alone; they never produce canonical bytes, and a hash is
never taken over their output.

Project files, lock files, build metadata, host worlds, and canonical value
encodings use VIBON. JSON is the interchange format of CLI and MCP responses
only.

## Project file

A project is rooted by `project.vibon`, one `@project.v2` record:

```vibon
{
  format = @project.v2
  package = {name = "hello" version = "0.1.0"}
  targets = [
    {
      name = @hello
      kind = @bin
      root = "src/hello"
      entry = @hello.main.main
      effects = [@std.env.EnvReadArgs @std.fs.DirReadText @std.io.StdoutText]
      grants = [
        @args = {provider = @host.env.args resource = {kind = @processArguments} after = []}
        @notes = {
          provider = @host.fs.directory
          resource = {kind = @argumentPath index = 0u64 source = @args}
          policy = {
            format = @scopePolicy.v1
            family = @filesystem
            expression = {
              kind = @fileRule
              root = @notes
              prefix = []
              depth = @tree
              actions = [@read]
              names = {kind = @suffix value = ".txt"}
            }
          }
          after = [@args]
        }
        @out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}
      ]
    }
  ]
  dependencies = [=]
}
```

This target reads `.txt` files, and nothing else, anywhere under the
directory named by the program's first argument, and writes to standard
output.

| Record | Fields, in canonical order | Constraint |
| --- | --- | --- |
| project | `format`, `package`, `targets`, `dependencies` | all required; `targets` a list with at least one target; `dependencies` a dict from `Str` name to dependency, possibly empty |
| package | `name`, `version` | strings; `name` satisfies the source identifier grammar, is not a reserved word, and is camelCase, which here means that its first letter is lower case; `version` is one semantic version, never a range |
| target | `name`, `kind`, `root`, `entry`, `effects`, `grants` | `name` is a one-part atom whose part is a word that is not a reserved word; `kind` is `@bin` or `@lib`; `root` a `Str`; a binary requires `entry` (an entity reference), `effects` (a list of entity references), and `grants` (a dict from leaf atom to grant binding); a library omits all three |
| grant binding | `provider`, `resource`, `policy`, `limits`, `after` | `provider`, `resource`, `after` required; `policy` and `limits` optional; a present `limits` holds at least one bound; see [Targets](#targets) |
| resource | `kind`, then the fields the [provider table](#targets) names for that kind, in its order | all required; `kind` is one of the table's resource kinds |
| limits | `invocations`, `inputBytes`, `outputBytes` | each an optional `U64`; at least one present |
| path dependency | `kind`, `path` | `kind` is `@path`; `path` a `Str`, relative to the directory of the project file that declares it and confined beneath the root project's directory |
| Git dependency | `kind`, `git`, `rev` | `kind` is `@git`; `git` is an HTTPS URL without userinfo; `rev` is 40 lower-case hexadecimal digits |

A `format` other than `@project.v2` is rejected under the
[schema rules](#schemas); there is no fallback and no automatic migration.
`project.vib` is never searched.

Project tooling preserves comments where it can and rewrites changed data
with the source-preserving formatter.

### Discovery and the source snapshot

Discovery starts at a given directory, or at a given file's parent, and
examines that directory and each ancestor. The first directory that contains
a regular file named exactly `project.vibon` is the project root. No such
file is `@project.notFound`. If the nearest marker cannot be read or
decoded, discovery reports that failure and does not fall back to an older
ancestor. A marker that is a symbolic link or junction is a project
filesystem failure.

Every target `root` MUST be a non-empty relative path without `.` or `..`
parts. Its canonical directory MUST exist inside the canonical project root,
compared by path components; otherwise it is `@project.invalidTargetRoot`.
Canonical target roots MUST be pairwise disjoint, neither equal nor nested,
or the later one is `@project.overlappingTargetRoots` at its `root` value,
with no related span. A file belongs to the package of the nearest
`project.vibon` above it, so a target root MUST NOT lie at or beneath a
directory inside the project root that holds another `project.vibon`: such
a root is `@project.invalidTargetRoot` at its `root` value, related to that
marker at offset 0. These checks finish before any source directory is
listed. A `project.vibon` found in a directory walked beneath a target root
is the same fault, decided when that directory is listed and before any
source byte beneath it is read.

Below a root, a symbolic link or junction MUST resolve inside both the
project root and its own source root. An escaping link or a directory cycle
is `@module.pathEscape`; a dangling or unreadable link is
`@module.ioError`. A canonical directory is walked once, and a linked file
is admitted once, at its first path in sorted order. A source root MUST NOT
itself be a link. No source byte is read before these checks pass. Either
diagnostic on a directory entry names that entry's project-relative path as
its source, at offset 0.

A regular file is a module only when its extension is exactly `.vib`. Every
file and directory name on a module's path MUST satisfy the source identifier
grammar and MUST NOT be a reserved word, or the path is
`@module.invalidSegment`. Names are compared with
exact case. Two paths under one root that differ only by case are
`@module.caseCollision` on every host, at offset 0 of the later path in
source-identity order with no related span, and on a case-insensitive
filesystem
a reference whose case differs from the file's actual name is
`@module.unknownPath`. A file `text.vib` beside a directory `text/` that
holds a module is `@module.fileDirectoryCollision`; the layout is a function
of the module files, so a directory that holds no module is no part of it
and collides with nothing. Entries are sorted by project-relative
path. Source identities are project-relative paths with `/` separators, and
bytes are copied exactly into an immutable snapshot: repeated snapshots of an
unchanged tree are identical. The source identity of an embedded
[standard library](#the-standard-library) module is its module path written as
the module atom, such as `@std.io`; spans, related spans, and source origins
in the library carry it. It cannot collide with a project file's identity,
which is a path ending in `.vib`. Later phases receive the snapshot and no
filesystem access.

The optional top-level `tests/` directory is the source root of the reserved
test unit `@tests`, walked under the same rules and required to be disjoint
from every target root: a target root that overlaps it is
`@project.overlappingTargetRoots` at that target's `root` value. A `tests`
at the project root that is a link or not a directory is
`@project.invalidTargetRoot` with the source `tests`, at offset 0. A target
or dependency named `tests`, `std`, or `workspace` is
`@project.reservedUnitName`.

## Packages, units, and targets

A package has a name and a semantic version, which are provenance: they are
part of every declaration's identity and never appear in a reference.
Dependency selection is exact; there is no version solving.

A **unit** is one local target, the reserved unit `@tests`, the embedded
standard library `@std`, or one library target of a dependency package. The
first part of every code-reference atom names a unit, and a unit's name is
global: one name means one unit in the whole snapshot, whichever project
file declares it. Target names, dependency keys, and the two reserved units
share that namespace. Two different units with one name, among them a
transitive dependency named like a root target, are `@project.duplicateName`
at the later name in discovery order, a target's `name` value or a
dependency's key, related to the earlier one. Two entries that reach one
library target of one package name one unit, which is no fault. Because
roots are disjoint, every module belongs to exactly one unit and has exactly
one canonical path.

The units a module can name are closed: its own unit, `@std`, and the
dependencies its own project file declares; a module of a binary target can
also name every library target of its own package, and a module of `@tests`
every local target. A path whose first part is any other unit, including
`@tests` from a target, a binary target from a library or another binary
target, another library target of its own package from a library, a
dependency of a dependency, and an undeclared unit, is `@module.unknownPath`
at the reference. A library therefore names only libraries, and only
`@tests` names a binary target. Together with the acyclic dependency graph
this keeps the unit graph acyclic.

A library target has no entry. Its surface is every public declaration of
every module under its root.

### Targets

A binary target names an entry and states, as data, everything the program is
allowed to do.

`entry` is a declaration reference whose first part MUST be the target's own
name (`@project.entryOutsideTarget` otherwise). It MUST resolve to a
module-level `proc` with an **entry signature**:

- every parameter is a bare name, with no labelled parameters;
- every parameter type is a **grant shape**: an operation interface value
  type, `Option` of one, or a record whose fields are grant shapes; and
- the result type is `ExitCode` from `@std.process`, a wrapper over `U8`.

Anything else, and a bare `requires` on the entry, which no call site could
discharge, is `@project.invalidEntrySignature`; a path that resolves to
another kind of entity is `@name.wrongEntityKind`, and one that resolves to
nothing, a path into a module that does not exist included, is
`@name.unknownSymbol`. A diagnostic at a field of the target record, such
as the `entry`, `effects`, or `grants` field, has the field's value as its
primary span. The entry need not be
public or named `main`. Naming it in `entry` creates no import edge and does
not change its visibility. A library's target record has no `entry`
field, so an `entry` on a library is an unknown field of that closed
record shape, `@data.invalidShape` at the field name, as
[Project file](#project-file) states.

```vibra
use @std.env.EnvReadArgs enduse

use @std.fs.DirReadText enduse

use @std.io.StdoutText enduse

use @std.process.ExitCode enduse

proc main
  takes {args: EnvReadArgs notes: DirReadText out: Option(StdoutText)}
  returns code: ExitCode
  performs {EnvReadArgs DirReadText StdoutText}
  do
    return ExitCode(0u8)
endproc
```

A declared type over a grant, such as `type LogDir of DirWriteText` with a
private representation, is not an entry parameter type. Only its own module
can construct it, so no project file can bind one: the entry takes the
operation interface, and the program calls that module to wrap it. A tuple
of grants is not one either, because a binding names what it binds.

`effects` is the target's **static admission ceiling**: a list of entity
references to operation interfaces, without repeats. The list is a row in
data form, checked as a [row](03-effects.md#effect-ceilings) is: an entry
that is not an operation interface, one that resolves to nothing included,
is `@effect.invalidReference` at that entry, and a later repeat of an
interface is `@effect.duplicateRoot` at the repeat, related to the first.
The entry's written
`performs` row, and the row of every startup step, MUST be contained in it,
or the project is `@effect.outsideCeiling` at the `effects` field: once for
each interface of the entry's row outside it, related to that `performs`
entry, and once for each startup step outside it, related to that step's
recipe. An interface in the list that neither the entry nor a startup step
performs is the warning `@contract.unusedEffect` at that entry of the list.
The warning is decided whenever the entry and the list check, from the
entry's written row and the startup step of every recipe whose `source`
names a leaf of the entry, even when another recipe has a fault. The list
grants nothing.

`grants` is a dict of **binding recipes**, one for each grant the entry
takes, keyed by the name of what it binds.

Each recipe binds one **grant leaf**. A parameter of an operation interface
type, or of `Option` of one, is a leaf, named by the parameter: `@notes`. A
parameter of a record type has one leaf for each field, named by the
parameter and the field, and so on through nested records: `@logs.reader`.
The dict's keys MUST be exactly the entry's leaves. A missing or extra key
is `@grant.invalidBinding` at the `grants` field, related to the parameter
that the key's first part names; an extra key whose first part names no
parameter has no related span.

A recipe has:

- `provider`: an atom naming a registered issuer of the table below. The
  leaf's type, or the payload of its `Option`, MUST be one of the issuer's
  grant types.
- `resource`: a record that says which resource the issuer binds, of a kind
  the issuer accepts. A resource that is read from the process (an
  `@argumentPath` or a `@variablePath`) names in `source` the leaf whose
  grant performs that read: a leaf of type `EnvReadArgs` for an argument, a
  leaf of type `EnvReadVar` whose `names` include the variable for a
  variable. No recipe reads the environment by itself. A resource record
  that lacks a field its kind requires is a shape fault of the project
  file, `@data.invalidShape` at the resource record, found when the file is
  decoded.
- `policy`: for `@host.fs.directory` only, and required there: a
  `@scopePolicy.v1` document of family `@filesystem`, defined in the
  [effects chapter](03-effects.md#scope-policies). Its rules name this
  leaf as their root. The grant permits exactly the operation the leaf's
  interface names, within the policy. A policy describes; it
  authorizes nothing by itself. A policy is decoded before the provider
  is asked whether it takes one, so a malformed policy on another provider
  is `@grant.invalidPolicy` only, and a well-formed one there is
  `@grant.invalidBinding` at the policy.
- `limits`: optional record of `invocations`, `inputBytes`, and
  `outputBytes`, each an optional `U64` upper bound for the life of the
  process. A present record holds at least one bound; a grant with no limit
  omits `limits`, exactly as its
  [projection](06-runtime.md#audit-trace) does. A `limits` with no field
  is the empty tuple and `@data.invalidShape`.
- `after`: a list, without repeats, of leaves this recipe must be acquired
  after. It MUST contain the recipe's `source` leaf when it has one. Every
  name in it MUST be a key of `grants`. The `after` relation MUST be
  acyclic, or the project is `@grant.bindingCycle` at each entry of `after`
  that closes a cycle. The entries that close cycles are found by a
  depth-first walk that starts from each leaf it has not yet reached, in
  the UTF-8 byte order of their spellings, and follows each `after` list in
  its written order; an entry closes a cycle when it leads back to a leaf
  the walk is still inside. Its related spans are the entries of `after`
  on the shortest chain from the leaf the closing entry names back to the
  leaf whose list holds it, each list followed in its written order, in
  chain order; an entry that names its own leaf has no related span. So
  for `@a` after `@b` and `@b` after `@a` the fault is at the entry `@a` of
  `@b`'s list, related to the entry `@b` of `@a`'s list.

| Provider | Grant types | Resource kinds |
| --- | --- | --- |
| `@host.fs.directory` | `DirReadBytes`, `DirReadText`, `DirList`, `DirWriteBytes`, `DirWriteText`, `DirStat` | `@fixedPath` with `path`; `@argumentPath` with `index` and `source`; `@variablePath` with `name` and `source` |
| `@host.io.stdin` | `StdinText`, `StdinBytes` | `@processStream` |
| `@host.io.stdout` | `StdoutText`, `StdoutBytes` | `@processStream` |
| `@host.io.stderr` | `StderrText`, `StderrBytes` | `@processStream` |
| `@host.env.vars` | `EnvReadVar` | `@variableSet` with `names`, a list of exact names |
| `@host.env.args` | `EnvReadArgs` | `@processArguments` |
| `@host.time.wall` | `WallClock` | `@systemClock` |
| `@host.time.monotonic` | `MonotonicClock` | `@systemClock` |
| `@host.random` | `RandomBytes` | `@systemRandom` |

A `@fixedPath` is absolute, or relative to the process's working directory
at startup. A path taken from an argument or variable is read once, at
startup, through the `source` leaf's grant; the read is a startup step whose
row is that grant's interface, and it is recorded in the
[audit trace](06-runtime.md#audit-trace). The read is an invocation of the
`source` grant: it reserves on that grant's counters, so it counts against
the `source` leaf's `limits` and leaves less to the entry. A typed error of
the read that the issuer's row below does not list as a refusal, such as
`limitExceeded` or `outcomeUnknown`, is a failure of the leaf that needed
it. Of a variable read, `notPresent` is the refusal "a variable that is not
present" and `notUnicode` the refusal "the path is not Unicode", since the
value is the path. Of an argument read, `notUnicode` is a failure. In each
case the issuer opens the directory once and the grant holds that directory
object; a path string is never authority. The table is closed; a project
cannot add a provider.

Project checking validates every recipe: the issuer exists and issues the
leaf's type, the resource kind is one the issuer accepts, the `source` leaf
exists with the grant type the read needs, the policy is well-formed for the
issuer and names this leaf as its root, and `after` is well-formed. Any
other case is `@grant.invalidBinding` at the offending field; an invalid
policy is `@grant.invalidPolicy`. A missing or invalid recipe fails the
build, for a required and an optional leaf alike. A recipe that cannot
become a leaf, because its key is no leaf of the entry, its provider is
unknown, or no provider issues its leaf's type, is reported once and takes
no further part: a `source` or an `after` entry that names its key is not
reported again, and no cycle through it is sought. A policy that does not
decode is reported once, and its recipe is not also reported as lacking
one.

### Startup order

The runtime processes the leaves one at a time. Every leaf starts
**unprocessed**. A leaf is **ready** when every leaf in its `after` list is
processed. Repeatedly, among the unprocessed ready leaves, the runtime takes
the one whose full canonical atom spelling (`@notes`, `@logs.reader`) is
smallest in UTF-8 byte order, attempts to acquire it, and marks it
**processed** whether it was acquired or bound absent. Readiness is
recomputed after each leaf. A processed leaf is never selected again, and
because `after` is acyclic the sequence reaches every leaf unless startup
fails first. This is the only startup order; the project file's written
order plays no part. The effects, tooling, and runtime chapters refer to
it.

Each attempt has exactly one of three outcomes, decided by the issuer's
row. Anything the row does not list as acquired or refused is a failure:

| Provider | Refused | Failed |
| --- | --- | --- |
| `@host.fs.directory` | the path names nothing; the path names something that is not a directory; the operating system denies the process permission to open the directory; the path is not Unicode; an `@argumentPath` index at or beyond the end of the argument list, which `index` counts from zero without the executable's path; a `@variablePath` variable that is not present | any other error opening the directory; a directory on which the driver cannot enforce the leaf's policy: one that is itself a symbolic link, a junction, or another reparse point, one on a remote volume, or one on a volume that cannot report the real names and link counts of its entries |
| `@host.io.stdin`, `@host.io.stdout`, `@host.io.stderr` | the process has no such stream | any other error obtaining the stream |
| `@host.env.vars`, `@host.env.args`, `@host.time.wall`, `@host.time.monotonic`, `@host.random` | never | the operating system cannot provide the resource |

- **Acquired.** The leaf is bound to its grant.
- **Refused.** A refused optional leaf is bound to `Option.none()` and the
  sequence continues. A refused required leaf stops the sequence: startup
  fails with `@grant.requiredUnavailable`.
- **Failed.** A failure stops the sequence for a required and an optional
  leaf alike: startup fails with `@grant.acquisitionFailed`. A failure never
  becomes an absence.

Both diagnostics are startup results with the leaf's binding recipe in the
project file as their primary span, the record that is the value of the
leaf's entry in `grants`, and the entry does not run. The `@startup` events
of the [audit trace](06-runtime.md#audit-trace) and the startup record of
the [tooling chapter](05-tooling.md#command-payloads) report each leaf with
these same three outcomes. A driver the platform does
not support at all is a different case: it is rejected at admission, as
`@tool.unavailable` at the target's `name` value, before any leaf is
processed. `@host.fs.directory` has a driver on Windows, Linux, and macOS;
on a platform with none, admission refuses a target with a directory leaf.

The [runtime chapter](06-runtime.md#entry-outcome) defines the outcomes,
the release of the acquired grants on every ending of the process, a
failed startup included, and how the exit code is reported.

## Modules and imports

Every `.vib` file is one module. Its identity is its unit followed by its
root-relative path without the extension, with separators replaced by dots.
A file does not declare its own identity.

Resolving `@unit.c1…cn` walks the parts from the unit's root, descending
while a part names a directory and stopping at the first part that names a
`.vib` file. The layout rules leave no step a choice. Parts that remain
resolve against the module's declarations. A walk that reaches no module is
`@module.unknownPath`.

```vibra
use @std.fs.DirReadText enduse

use @hello.model enduse

use @billing.cents as money enduse
```

An import names a module or one public top-level declaration of a module.
The local name is the path's last part unless `as` gives another. A module
import makes the module's public declarations reachable as `name.Decl`. A
declaration import binds the name to that declaration in every namespace it
occupies, so its members are reached through it: `Ordering.less`. A path
that resolves to anything else, such as a member of a declaration, a case,
or a field, is `@name.wrongEntityKind` at the import.

Resolution is total and access is not. A path resolves to a private
declaration as it does to a public one, and the referring position applies
its own rule: an import of a private declaration is `@name.privateAccess`,
relating the declaration, while a target's `entry` may name a private one.
Access applies to members as to top-level declarations: a path from another
module that reaches a private static member through its type is
`@name.privateAccess` at the member's name, relating the member. A member of
an interface or an `impl` has the interface's access, and a case or a record
field the type's, as the
[source chapter](01-source-language.md#declarations) states. Within its own
module every declaration is visible.

**Imports MUST NOT form a cycle.** An import whose target module imports,
directly or through any chain of imports, the importing module is
`@module.importCycle` at the later edge, relating the earlier edges. The edges
are taken in the order of the importing module's source identity, then of the
start of the `use` path, and each is added to the graph unless its target
already reaches its importer through the edges added before it. Such an edge is
the later edge: it is reported at its path and left out, and its related spans
are the paths of the shortest chain of added edges from its target back to its
importer, in chain order. A module that imports itself has no related span. The
same holds between units: package dependencies form a directed acyclic graph,
and a dependency cycle is `@project.dependencyCycle`. Declarations inside one
module may refer to each other freely.

String paths, relative imports, wildcard and selective imports, extension
search, directory index modules, and re-exports do not exist.

Apart from the prelude, the standard library is imported like any other
package. The modules that declare the prelude are in every checked graph.
A module path that the embedded library does not ship is `@module.unknownPath`,
as for any other missing module.

## Dependencies and lock

A dependency is local (`kind = @path`) or an exact Git revision
(`kind = @git`). A dependency's key is the name of the library target it
binds in the dependency's package; there is no renaming. A key that names no
target of the package is `@name.unknownSymbol` at the key, and a key that
names a binary target is `@name.wrongEntityKind` at the key: a dependency
never binds a binary target.

A `path` is relative to the directory of the project file that declares it,
and that directory holds the dependency's `project.vibon`; when it holds
none, the dependency is `@project.notFound` at its `path` value. The
directory MUST be the root project's directory, which is then a cycle, or
lie beneath it: the path is checked first as written, then by its canonical
directory, so a link that resolves inside the root is accepted and one that
resolves outside it is `@module.pathEscape` at the `path` value. Discovery
takes the project files breadth-first from the root project, each file's
entries in dict order. As with imports, an entry is added to the dependency
graph unless its package already reaches the declaring package through the
entries added before it; such an entry, one naming the root project
included, is `@project.dependencyCycle` at that entry, related to the
entries of the shortest such chain in chain order, and an entry that names
its own package has no related span.

`vibra project sync` exports each Git revision into `dep/<name>/` without
repository metadata and writes `project-lock.vibon`, one `@projectLock.v2`
record. Check, test, run, and build work offline from the project tree and
the lock. A lock is required exactly when a Git dependency is declared:
while every dependency is `@path`, `project-lock.vibon` is neither read nor
required. Local dependencies are not copied and are fingerprinted in every
snapshot. Their modules and project files are the workspace's own code: the
tooling chapter's edits reach them as they reach the root project's.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@projectLock.v2` | required |
| `project` | `Str` digest | `sha256:` and the SHA-256 of the exact bytes of `project.vibon` when the lock was written; a hash of input bytes, not of canonical bytes |
| `dependencies` | dict from `Str` name to lock entry | one entry per declared dependency, no more and no fewer |

A lock entry has `kind` (`@path` or `@git`); for `@path`, `path` (`Str`);
for `@git`, `git` (`Str`), `rev` (`Str`, 40 lower-case hexadecimal digits),
`vendorPath` (`Str`, the project-relative vendor directory), and
`contentHash` (`Str`, the [content hash](#content-hash) of the vendored
tree); then `dependencies` (list of `Str`, the names the dependency's own
project declares, sorted by UTF-8 bytes).

The example shows the shape. Its `project` digest is a placeholder, not the
digest of any project file in this chapter; its `contentHash` is the test
vector of [Content hash](#content-hash).

```vibon
{
  format = @projectLock.v2
  project = "sha256:244210e48437b6556980a70249a99369934a352429034cef9d7bd253b3bf2c01"
  dependencies = [
    "money" = {
      kind = @git
      git = "https://example.com/money.git"
      rev = "0123456789abcdef0123456789abcdef01234567"
      vendorPath = "dep/money"
      contentHash = "sha256:8ea702dc6eeac8cc73563dad98200ef105fcb23af61a46a23afce628c2ad5068"
      dependencies = []
    }
  ]
}
```

The four commands reject, at the project-data span named: where a lock is
required, a lock whose `project` digest differs from the project file, or a
dependency set that differs from the project's, `@project.staleLock` at the
lock's `format` field, and a missing vendor directory or vendored content
whose content hash differs from the lock, `@project.staleLock` at that lock
entry; a path dependency outside the root project's directory,
`@module.pathEscape` at its `path`, as above; and an import of an undeclared
unit, `@module.unknownPath` at the import as
[Packages, units, and targets](#packages-units-and-targets) states.

#### Content hash

The content hash of a file tree is `sha256:` and 64 lower-case hexadecimal
digits of the SHA-256 of these bytes, in order:

1. the ASCII text `vibraContentHashV2`;
2. one zero byte;
3. the number of regular files, as a big-endian 64-bit integer;
4. per file, in the order of the UTF-8 bytes of their paths, two byte
   strings each preceded by its length as a big-endian 64-bit integer: the
   tree-relative path with `/` separators, then the file's exact bytes.

Directories contribute nothing, and a symbolic link or junction in the tree
is `@module.pathEscape`. Test vector: one file `src/lib.vib` holding the
bytes `fn f returns answer: Str do return "ok" endfn` hashes to
`sha256:8ea702dc6eeac8cc73563dad98200ef105fcb23af61a46a23afce628c2ad5068`.

There is no registry, version range, automatic upgrade, lifecycle script, or
dependency-provided executable.

### The standard library

The standard library is embedded in the toolchain at build time. Its
authority is that embedding: nothing a project supplies can add to it or
replace it. `check`, `run`, `test`, and `build` never read it from the
project, an installation directory, a cache, or the network.

Its manifest is a closed `@stdlibManifest.v2` record. At load the
toolchain checks every module against its digest; every `external`
declaration against the registry's signature and owner; every `native`
symbol against an implemented native; and that each language role is
claimed exactly once, on a declaration of the shape the
[type chapter](02-type-system.md#language-core-and-standard-library)
requires. A mismatch is a toolchain defect, reported as
`@runtime.invalidCheckedProgram` with the `@command.trap` result, never a
fallback.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@stdlibManifest.v2` | required |
| `package` | record `name: Str`, `version: Str` | the embedded package |
| `modules` | list of module entries sorted by `path` | every embedded module |
| `symbols` | record `compiler`, `host`, `nativeSymbol`: each a list of `Str` sorted by UTF-8 bytes, possibly empty | the wire symbols the modules may bind; `nativeSymbol` lists the `native` symbols, since the reserved word `native` is no field name. An empty `nativeSymbol` list is valid: acceleration is an optimization the manifest declares, and without it the interpreter runs every Vibra body |

A module entry has `path` (the module atom), `digest` (`Str`, `sha256:` and
the SHA-256 of the module's exact bytes), and `languageRoles` (list of role
atoms, possibly empty).

```vibon
{
  format = @stdlibManifest.v2
  package = {name = "std" version = "0.0.2"}
  modules = [
    {
      path = @std.bool
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
      languageRoles = [@bool]
    }
    {
      path = @std.builtin
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
      languageRoles = []
    }
  ]
  symbols = {
    compiler = ["i32.addChecked" "list.length" "list.next"]
    host = ["io.stdoutText"]
    nativeSymbol = []
  }
}
```

The package enters resolution as unit `@std`. Its modules are:

| Module | Contents |
| --- | --- |
| `@std.core` | `Equatable`, `Ordered`, `Ordering`, `From`, `TryFrom`, `ConversionError`, `ArithmeticError` |
| `@std.bool`, `@std.str`, `@std.bytes` | the three wrapper and variant types and their members |
| `@std.option`, `@std.result` | `Option`, `Result` |
| `@std.iter` | `Iter` and the four adapter types |
| `@std.builtin` | the declarations of the builtin types, with their members and implementations; never imported, reached through the prelude |
| `@std.assert` | assertions, usable only from `@tests` |
| `@std.test` | `TestWorld` |
| `@std.process` | `ExitCode` |
| `@std.policy` | `ScopeError`, the error of a narrowing and, as `invalidPath`, of a rejected `RelativePath` construction, and `GrantLimits`; it imports nothing, so every operation module can import it |
| `@std.io` | the operation interfaces and error type of its host registry rows, and the procedures `readAllText` and `readAllBytes` |
| `@std.fs` | the operation interfaces and error types of its host registry rows, `RelativePath` with its predicate `validNames`, bound to the total compiler row `fs.validNames`, and the policy and selector types of the [scope policies](03-effects.md#scope-policies): `FsPolicy`, `NameTest`, `FileDepth`, `DirDepth`, `FileAction`, `DirAction` |
| `@std.env`, `@std.time`, `@std.random` | the operation interfaces and error types of the host registry |

`readAllText` and `readAllBytes` read standard input to its end in source.
Each takes the grant of `StdinText` or `StdinBytes`, has that interface as
its row, and awaits the interface's `read` with a count of 65,536 until it
returns the empty value; it returns the concatenation, or the first error.
Each turn of the loop is an invocation, and the
[runtime chapter](06-runtime.md#closed-operation-semantics) says what a
read through a bound smaller than the input returns. A program that needs
another count calls the member itself.

The embedded library gets no exemption from the rule that imports do not
form a cycle.

Adding a module or symbol is a change to this specification and to the
runtime registry. An embedded module's source identity is its module atom, as
[the source snapshot](#discovery-and-the-source-snapshot) defines, so no
project module shares it.

## Tests

Every `.vib` file under `tests/` is a module of the unit `@tests`:
`tests/math/add.vib` is `@tests.math.add`. Test modules are part of the
snapshot but of no target. A target module cannot name `@tests`
(`@module.unknownPath`). A `test` declaration outside `@tests` is
`@module.testOutsideTests` over the whole declaration.

```vibra
use @std.assert enduse

use @std.test.TestWorld enduse

use @std.fs.DirReadText enduse

use @std.fs.RelativePath enduse

use @hello.notes enduse

test "counts the lines of a note"
  takes {world: TestWorld}
  performs {TestWorld DirReadText}
  do
    let Result.ok(value: path) be RelativePath(["a.txt"]) endlet
    let {readText: reader} be await TestWorld.directory(world files: [path: "x\ny"])
    endlet
    assert.equal(Result.ok(value: 2u64) await notes.countLines(reader path))
endtest
```

The first `let` needs no `else`: the construction has constant operands, so
the checker evaluates it and knows it succeeds. `files:` is the labelled
parameter of `directory`, and the `assert.equal` call types its first
operand from its second, as the
[type chapter](02-type-system.md#inference-and-checking) describes.

A test's identity is its module and its decoded name. Names compare by exact
scalar sequence and MUST be unique within a module (`@name.redeclaration`).
Discovery order is ascending module identity by UTF-8 bytes, then declaration
order.

A module that declares a test MUST contain an import that resolves to the
module `@std.assert`, under any local name
(`@module.missingRequiredImport`). There is no test-only prelude and no
private-access exception.

### Test worlds and grants

Every test runs in a fresh, deterministic, in-memory host world, in a
procedure context the runner owns. The world's clock, random source,
filesystem, environment, arguments, and standard streams are those of the
default `@hostWorld.v2` document unless a conformance case supplies
another. A project has no field for a world.

A test has no ambient authority. A test without `takes` receives no grant and
can perform no host operation. A test with `takes {world: TestWorld}`
receives the sealed root grant of its own world from the runner. `TestWorld`
is an operation interface: its procedures derive grants for that world's
resources, each scoped by explicit fixture data, and it MUST appear in the
test's `performs` row like any other operation interface. No binding recipe
can name `TestWorld`, so no target can obtain one.

`TestWorld` has these members. Each is a `proc` that takes the world as its
one required parameter `{world: Self}`, takes its fixture data as labelled
parameters with the constant defaults shown, performs only `TestWorld`, and
cannot fail for a well-formed fixture.

| Member | Labelled parameters | Returns |
| --- | --- | --- |
| `directory` | `files: Dict(RelativePath Str) be [=]` | a record of grants over one new fake directory holding those UTF-8 files: `{readBytes: DirReadBytes readText: DirReadText list: DirList writeBytes: DirWriteBytes writeText: DirWriteText stat: DirStat}` |
| `streams` | `stdin: Str be ""` | `{stdinText: StdinText stdinBytes: StdinBytes stdoutText: StdoutText stdoutBytes: StdoutBytes stderrText: StderrText stderrBytes: StderrBytes}` |
| `environment` | `variables: Dict(Str Str) be [=]`, `arguments: List(Str) be []` | `{variables: EnvReadVar arguments: EnvReadArgs}` |
| `clocks` | none | `{wall: WallClock monotonic: MonotonicClock}` |
| `random` | none | `RandomBytes` |
| `output` | none | `{stdout: Bytes stderr: Bytes}`: what the test has written so far |

A test takes the grants it needs out of a returned record by pattern and
narrows them with the ordinary restriction functions. Grants from one
test's world are unusable in another. The members behave as follows:

- Each member is a row of the closed test-world registry of the
  [runtime chapter](06-runtime.md#host-registry), bound with
  `external @host` in `@std.test`. A call reaches no external resource and
  appends no `@host` event to the test's trace; the operations a test then
  performs with the derived grants do. In those events a grant derived from
  a `TestWorld` projects its origin as `{kind = @testWorld}`, never as a
  startup leaf, as the [audit trace](06-runtime.md#audit-trace) defines.
- Each grant `directory` returns permits its own action everywhere in the
  new directory, with no limits: a `files` rule with `prefix = []`,
  `depth: @tree`, and `anyName` for the read and write grants, a
  `directories` rule of `depth: @tree` for `list`, and for `stat`, whose
  request on a directory the directory rules decide and on any other entry
  the file rules decide, the `anyOf` of a `directories` rule and a `files`
  rule with `@stat`, both with `prefix = []` and `depth: @tree`, the file
  rule with `anyName`. A test narrows them with `restrict`, `sub`, and `limit`. A multi-name path in
  `files` implies its parent directories.
- A `files` argument that holds the empty path, or in which one key is a
  proper prefix of another so that one entry would be both a file and a
  directory, is a **conflicting fixture**, whether its keys are literals or
  computed. The call issues nothing and appends no event, and the test ends
  `@test.invalid` with `@test.conflictingFixture` at the `await` of the
  call. It is a fault of the test's setup, not a value the program sees and
  not a trap; the other tests run in their own worlds as usual.
- `directory` and `streams` make a new resource on every call. `streams`
  makes new standard streams whose input is its `stdin` argument.
- `environment`, `clocks`, and `random` return grants over the world's one
  environment, one clock pair, and one random state, so two calls share
  state; `environment` sets the world's variables and arguments on each
  call. The `EnvReadVar` grant it returns permits every name.
- `output` returns everything written through every stream grant the
  test's world issued, per stream, in write order.

A test is checked against its written row. Selecting a test is consent to run
it in its fake world only; no test reaches a real host resource.

### Assertions

`@std.assert` declares exactly these members. Each is an
`external @compiler` declaration bound to one of the
[assertion rows](06-runtime.md#assertion-operations) of the compiler
intrinsic registry. Outside `@tests`, a use of a declaration bound to an
assertion row, as a callee or as a value, is
`@module.assertionOutsideTests` at the use.

| Member | Signature | Passes when |
| --- | --- | --- |
| `assert.true` | `Fn({Bool} Void)` | the operand is `true` |
| `assert.false` | `Fn({Bool} Void)` | the operand is `false` |
| `assert.equal(T)` | `Fn({T T} Void)` with `given {T: Encodable}`, expected then actual | both operands have the same canonical value encoding |

`assert.equal` is bound by `T: Encodable`, the interface of
[Interfaces](02-type-system.md#interfaces) whose conforming types have a
canonical encoding. An operand type that is not `Encodable`, such as one
that contains a callable type or
[holds a grant](03-effects.md#capability-values), leaves the bound
unsatisfied: `@type.unsatisfiedBound` at the operand that fixes `T`, related
to the bound, as for any bound. A generic helper passes its own parameter to
`assert.equal` when its `given` bounds that parameter by `Encodable`. The
comparison uses the canonical value encoding and gives ordinary code no
equality.

A false assertion records one structured failure, with the assertion's name,
the canonical encodings of the expected and actual values, and the call's
span, and stops that test's body. It is not a trap, a `Result`, or a host
event. Each test ends as exactly one of `@test.passed`,
`@test.assertionFailed`, `@test.invalid`, `@test.unavailable`,
`@test.trap`, or `@test.exhausted`. A test is `@test.invalid` when its
selection has static errors or when its fixture conflicts.

Before any selected test runs, the runner checks every selected test module
and its import closure. An error there makes every selected test
`@test.invalid` and none runs. A selected test whose declaration-dependency
closure contains a form the toolchain does not yet implement is
`@test.unavailable` with `@tool.unavailable` at the form; other tests still
run. A trap ends only its own test. Each test starts with fresh values, a
fresh world, and an empty audit trace. With no selector all tests are
selected; an unknown explicit selector is invalid input.

## Build products

[`vibra build`](05-tooling.md#command-surface) emits one **pair** for
the selected platform, a native executable and its manifest, a canonical
`@build.v3` record. The manifest describes the build. Only embedded data
participates in runtime admission.
Identical toolchain, snapshot, target, and platform profile MUST produce a
byte-identical pair. For each [qualification target](07-diagnostics-and-conformance.md#differential-execution)
the release MUST demonstrate this by comparing both files byte for byte
from two clean checkouts at different paths, offline with identical pins,
before distribution signing. The comparison MUST include any signature
already present in the linker's output.

The pair is one directory, its generation, holding two files with fixed
names. The executable is `program.exe` for a Windows triple and `program` for
any other, and the manifest is `program.build.vibon`. The name of the
generation directory is in neither file. [Build publication](05-tooling.md#build-publication)
defines selection, confinement and the lifetime of a returned path.

### Build manifest

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@build.v3` | required |
| `toolchain` | a [`@toolchain.v2`](05-tooling.md#snapshot-claim-and-witness-identity) record | the exact toolchain |
| `revision` | `Str` | the workspace revision the build was taken from |
| `target` | atom | the target's name |
| `triple` | `Str` | the platform triple, one of the [platform table](#platform-provenance) |
| `sources` | list of `{sourceId: Str digest: Str}` sorted by `sourceId` | every source the target and its dependencies contributed; `digest` is `sha256:` and the SHA-256 of the exact bytes |
| `dependencies` | list of `{name: Str contentHash: Str}` sorted by `name` | every dependency, with its content hash |
| `effects` | list of [entity reference records](06-runtime.md#types) | the target's admission ceiling, sorted by `path` |
| `grants` | dict from leaf atom to grant binding | the target's `grants` dict, as validated, each policy normalized |
| `registry` | record `major: U32`, `minor: U32`, `symbols: List(Str)` sorted | the host registry version the executable requires and the wire symbols it binds |
| `evidence` | [evidence record](#target-evidence) | what was checked: the entry's closure, its bindings, and its approval |
| `platform` | [platform record](#platform-provenance) | what the checked program was compiled and linked with |
| `outputs` | list of `{path: Str digest: Str}` sorted by `path` | the emitted payload files: exactly one, the executable |
| `semanticIdentity` | `Str` | `sha256:` and the SHA-256 of `vibraSemanticIdentityV2`, a zero byte, and the canonical bytes of the build's `@buildIdentity.v2` record |
| `artifactIdentity` | `Str` | `sha256:` and the SHA-256 of the executable's exact bytes; a hash of input bytes |

Every field is required, except where a table of this section says that a
field is omitted. A digest or an identity is `sha256:` and 64 lower-case
hexadecimal digits, except for the compound declaration identities in
[target evidence](#target-evidence). Text is sorted by its UTF-8 bytes,
and a sorted list has no repeated key.

An output's `path` is relative to the generation directory, so it is the
executable's file name alone. `outputs` does not list the manifest, whose
digest would have to cover itself, nor any object, scratch file, or later
signature. The **manifest digest** is `sha256:` and the SHA-256 of the
manifest file's exact bytes: the canonical text laid out, with its LF. It
stands outside the manifest, and no field of the record holds it.

A reader decodes the record under the [schema rules](#schemas). These
relations between fields are part of its value, and a record that breaks one
is `@data.invalidValue`:

- every sorted list is in its order;
- `cpu`, `callingConvention`, and the output's `path` are those of `triple`;
- `evidence.entry` is the `seed` of exactly one listed declaration;
- `evidence.bindings` has one entry per key of `grants`, with the identities
  that key's binding hashes to;
- `platform.inputs` has the form its table gives;
- `artifactIdentity` is the `digest` of the one output;
- `semanticIdentity` is the hash of the `@buildIdentity.v2` record formed
  from the manifest's own fields.

A reader of a pair also hashes the executable and compares it with
`artifactIdentity`. Any other major, `@build.v2` included, is refused by
format selection. There is no second writer and no reader for an earlier
major.

### Portable inputs

The semantic identity has its own preimage schema, so that the bytes it
hashes validate against a schema of their own. A `@buildIdentity.v2` record
has `format = @buildIdentity.v2` and then exactly the fields `toolchain`,
`revision`, `target`, `sources`, `dependencies`, `effects`, `grants`, and
`registry`, each with the type, order, and sorting it has in `@build.v3`.
It has no `evidence`, no `platform`, no `outputs`, and no identity field. It
depends on no emitted byte and on no platform triple. The toolchain forms it
from the same validated inputs as the build record and never stores it.

A source contributed when it is a module of the target or one a
contributing module imports.

The content hash of a `@git` dependency is that of its vendored tree. The
content hash of a local dependency is the [content hash](#content-hash) of
the files the snapshot captured for it, its project file and the modules of
its library target, each at its path relative to the dependency's
directory.

### Target evidence

`evidence` states, for review, which checked declarations the entry depends
on and under which policies and approval it was built. It is a function of
the toolchain, the snapshot, and the target. It enters neither identity of
the build: `revision` already covers every input it is computed from.

| Field | Type | Meaning |
| --- | --- | --- |
| `entry` | `Str` | the entry's declaration identity |
| `declarations` | list of `{path: Atom seed: Str claim: Str witness: Str}` sorted by `path`, then by `seed` | the entry's closure; no `seed` repeats; `claim` and `witness` are optional |
| `bindings` | list of `{leaf: Atom recipe: Str policy: Str}` sorted by `leaf` | one per grant leaf: its [recipe identity](05-tooling.md#command-payloads) and the [hash of its normalized policy](03-effects.md#the-wire-form); `policy` is omitted when the recipe has none |
| `approval` | optional `{identity: Str state: Atom}` | the approval document the snapshot holds for this target: its identity, and `@current` or `@stale` as this build's check decided it |

**Closure.** `declarations` is the least set that holds the entry and, for
each declaration it holds, every declaration a `uses` or a `choices` entry of
that declaration's member in its
[`@witness.v2` record](05-tooling.md#snapshot-claim-and-witness-identity)
names. So it follows the resolved references and the choices the checker made
that the source does not spell, across modules, dependencies, and the
embedded standard library.

- `path` and `seed` are the canonical path and the identity the witness
  record gives the declaration. An `impl` block that a choice names is listed
  by its own. For a member of an `impl` block, including an associated
  type choice, `seed` MUST be the block's identity followed by `.` and
  the member's identifier, as in the [index](05-tooling.md#index-records).
- A recursive group is reached whole, since each member reaches every other,
  and its members have one `witness`.
- A module is no entry of the list. It has neither a claim nor a witness.
- `claim` or `witness` is omitted exactly when the tooling chapter defines
  none for the declaration, as an `impl` block has no claim. An omission
  never stands for an identity that was not computed.
- A declaration the entry does not reach is not listed, even in a module of
  `sources`. An edit to it moves that source's digest and the revision, and
  no entry of this list.
- A host symbol is not a declaration. A symbol only startup performs is in
  `registry` and adds no entry here.

`approval` is omitted when the snapshot holds no approval document for the
target. A build checks the entry's claim, so the state is never
`@unchecked`. A stale approval does not refuse the build; the manifest
states it. Approvals of other targets are covered by `revision` alone.

### Platform provenance

The triple fixes the executable's name, the CPU baseline, and the calling
convention of generated code. No other triple is valid:

| `triple` | Executable | `cpu` | `callingConvention` |
| --- | --- | --- | --- |
| `x86_64-pc-windows-msvc` | `program.exe` | `x86-64` | `windows_fastcall` |
| `x86_64-unknown-linux-gnu` | `program` | `x86-64` | `system_v` |
| `aarch64-apple-darwin` | `program` | `aarch64` | `apple_aarch64` |

The fields of `platform`, in this order:

| Field | Type | Meaning |
| --- | --- | --- |
| `cpu` | `Str` | the CPU baseline |
| `callingConvention` | `Str` | the calling convention |
| `generator` | `{name: Str version: Str settings: D}`, `D` a dict from `Str` to `Str` | the code generator, its exact version, and every setting it was given |
| `descriptor` | `{runtimeAbi: U32 launchRecord: Str origins: Str}` | the runtime ABI version the executable requires, and the SHA-256 digests of the exact launch record and origin table bytes [embedded in it](06-runtime.md#native-execution) |
| `sdk`, `compiler`, `linker` | `Str` | the pinned version of each tool, one non-empty line; for Linux, `sdk` is that of the C library |
| `options` | list of `Str`, possibly empty | the linker options that name no path, as passed, in command order |
| `inputs` | list of link inputs | what the driver gives the linker, in command order |

A link input is one of these records. The list is one `@object`, then one
`@archive`, then every `@library`:

| `kind` | Further fields | Input |
| --- | --- | --- |
| `@object` | `digest: Str` | the generated object, by the SHA-256 of its exact bytes |
| `@archive` | `profile: @system`, `digest: Str` | the static runtime archive, by its launcher profile and the SHA-256 of its exact bytes |
| `@library` | `argument: Str` | a system library, by the exact argument that names it; the pinned SDK and compiler supply its file |

**Pins.** The installed toolchain ships one immutable platform profile per
triple. It fixes every value of this record except the digests of the object,
the launch record, and the origin table, and it includes the archive's
digest. No project file, command option, or environment variable changes a
pin. The driver compares the tools and the archive it finds with the profile,
in the order of the [driver refusals](05-tooling.md#native-driver-refusals),
and records a value only after it matched. A version or digest merely
observed on the machine is never recorded as its own pin.

**What is left out.** No field holds a path of the machine: an option whose
operand is a path (the output, a library directory, the system root) is not
listed, since the driver derives it, and neither are the names of the
object, the archive, or a scratch file. The record holds no time, host or
user name, environment value, process value, grant, callable, or plan.

### Assembly and comparison

The driver computes identities in prerequisite order: the portable record,
the embedded launch record and origin table, the object, the executable, and
then the manifest. All come from one checked target and the snapshot it was
checked from. No emitted byte depends on the digest of a file that contains
it.

The executable's bytes are those the pinned linker left in the file, read
back after it exits. Digests and comparisons between builds use them
unchanged, before any later signing. The macOS linker signs its output ad hoc
while it links. That signature is part of these bytes and is neither removed
nor normalized. A signature applied later makes another file, which this
manifest does not describe.

The example is a complete test vector: its file digest, identities, and
relations hold for the executable whose bytes are the ASCII text
`synthetic executable one` and one LF. The bytes behind its source, approval,
claim, witness, launch record, origin table, object, and archive digests are
synthetic, its closure and settings are shortened, and its pins are those of
no release. Its manifest digest is
`sha256:faf78a52b86056e08b1870f7baa6e6a9680117a2959cb0a01995d3647bc30149`.

```vibon
{
  format = @build.v3
  toolchain = {
    format = @toolchain.v2
    version = "0.0.2"
    grammar = "sourceV2"
    checker = "staticV2"
    stdlib = "sha256:7ce9b965dd2a2ba41bd518dcd13fb6b057cc97fecfd40aa691c49c3ff3ccf453"
    drivers = "systemV2"
    policy = "scopePolicyV1"
    registry = {major = 2u32 minor = 0u32}
  }
  revision = "sha256:c017fb5445c251e6a68139630a989ef4f8ec0c49551b8690bb57ea613faafaa0"
  target = @hello
  triple = "x86_64-pc-windows-msvc"
  sources = [
    {
      sourceId = "src/hello/main.vib"
      digest = "sha256:eefce06ed62f5cd32de3240a7c5f252fef9f9eb65caf1c93efd0fa2e232d0d84"
    }
  ]
  dependencies = []
  effects = [
    {
      path = @std.fs.DirReadText
      seed = "sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1"
    }
    {
      path = @std.io.StdoutText
      seed = "sha256:fe4d0fcafb6fef90ff00bf30700b9d76346269c0f4a5d1c919bda5399decda11"
    }
  ]
  grants = [
    @notes = {
      provider = @host.fs.directory
      resource = {kind = @fixedPath path = "notes"}
      policy = {
        format = @scopePolicy.v1
        family = @filesystem
        expression = {
          kind = @fileRule
          root = @notes
          prefix = []
          depth = @tree
          actions = [@read]
          names = {kind = @suffix value = ".txt"}
        }
      }
      after = []
    }
    @out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}
  ]
  registry = {major = 2u32 minor = 0u32 symbols = ["fs.readText" "io.stdoutText"]}
  evidence = {
    entry = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
    declarations = [
      {
        path = @hello.main.Note.impl."Equatable"
        seed = "sha256:fdad42b2ac200b8a3e71629ee08f88b7a2671c1e857af793c5469a259c4698cb"
        witness = "sha256:38d00c12c990a85a927c9e07364dd65e4f8668b93c80e948ba2571f6c1bd88a0"
      }
      {
        path = @hello.main.main
        seed = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
        claim = "sha256:d09c7cab65d00ecec3402464992a7e76834a31dea32395c5b21699cb7cbecebb"
        witness = "sha256:6093e26299057731696668db54029912590f8392ad4c04e2afa8a9adfade8b5c"
      }
      {
        path = @std.fs.DirReadText
        seed = "sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1"
        claim = "sha256:2b8860b7ed264fd82863b08c5de8208d7a97ae8651efdc8370d5207773c90ef7"
        witness = "sha256:59df1beb8dea9d49a616eb922cf04c8e33125534c3bde659776292c41e27132e"
      }
      {
        path = @std.io.StdoutText
        seed = "sha256:fe4d0fcafb6fef90ff00bf30700b9d76346269c0f4a5d1c919bda5399decda11"
        claim = "sha256:6ff200b05a0df5897928d37bfc360033eed9bb424f1e7debf26f94d5889696f9"
        witness = "sha256:40e1c0e82b616019479086925d4c9e7181c396cb017d5592772b729e35daa87c"
      }
      {
        path = @std.process.ExitCode
        seed = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
        claim = "sha256:5b6752c0cbc5961f9eb93b69916cff5abe283687b5151d18db4544f212eb3a16"
        witness = "sha256:dd8dfc99736bb9fcb37ae93226b7c1e4c62c1f68d6106b6de2511c8680576546"
      }
    ]
    bindings = [
      {
        leaf = @notes
        recipe = "sha256:f84f87e26cf9b2da59c836e2d657f11d34a9aa4f0eaa38738edcb0c057c43cc3"
        policy = "sha256:58c114444e78302a9bd01ba2d7b6fcca3f796881a634d2694999fba729093797"
      }
      {
        leaf = @out
        recipe = "sha256:bc9cfe0bf5e2ac24425de837e768594f0b6e88f4fb2964e74466e3c151e6e0a2"
      }
    ]
    approval = {
      identity = "sha256:5a20c2aed655e3ec17ec444592fd385c5a7135abdb2ee2f1b52ba5655f2327d0"
      state = @current
    }
  }
  platform = {
    cpu = "x86-64"
    callingConvention = "windows_fastcall"
    generator = {
      name = "cranelift"
      version = "0.136.2"
      settings = ["enable_verifier" = "true" "is_pic" = "true" "opt_level" = "none"]
    }
    descriptor = {
      runtimeAbi = 28u32
      launchRecord = "sha256:c7b5282e37cbf7560eae42c25048abe629e1c3a8581400b85a4753214ab375c6"
      origins = "sha256:5deb9601fbc4f7fa9b3fb50594e85d34b6c5368add93bd1155d342b9934388c2"
    }
    sdk = "10.0.22621.0"
    compiler = "14.43.34808"
    linker = "14.43.34808"
    options = ["/NOLOGO" "/MACHINE:X64" "/SUBSYSTEM:CONSOLE"]
    inputs = [
      {
        kind = @object
        digest = "sha256:c5e8063e3356285929e99da68f009d29267a6da2de1c2cc6551e25d6a860c65e"
      }
      {
        kind = @archive
        profile = @system
        digest = "sha256:58a2b94946578e74c783026a5ca8813d57be893e3ce5d48977ce7945147846de"
      }
      {kind = @library argument = "kernel32.lib"}
      {kind = @library argument = "/defaultlib:msvcrt"}
    ]
  }
  outputs = [
    {
      path = "program.exe"
      digest = "sha256:c4eb738fc8fbb6120ed9e3e539dde0bfef83ed892ae22c5fad2da161fc050412"
    }
  ]
  semanticIdentity = "sha256:122878e9e68e6c8d16916c51155843a820efbb2e59991fb23dd3d2810a7ab5b3"
  artifactIdentity = "sha256:c4eb738fc8fbb6120ed9e3e539dde0bfef83ed892ae22c5fad2da161fc050412"
}
```

The runtime chapter defines native execution.

## Exclusions

- import cycles and package dependency cycles;
- a package registry, version ranges, and a dependency solver;
- user-supplied host worlds, recorded-run replay, and real host resources in
  tests;
- user-defined issuers, providers, or registry symbols;
- executable project files, build scripts, and lifecycle hooks.
