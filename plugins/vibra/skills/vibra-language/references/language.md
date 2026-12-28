# Source and project guide

A project is a VIBON record with format `@project.v2`. The package name
must be a camelCase identifier. The [example](../examples/word-stats/project.vibon)
uses `wordStats` in the `word-stats` directory. Each target root maps
file paths to modules. For example,
`src/stats/count.vib` defines `@stats.count`. Its callers import that
module with `use @stats.count enduse` and call `count.summarize(text)`.
To import a single type use a path such as `use @std.fs.RelativePath enduse`.
Imports must be acyclic. Expose a declaration outside its module with
`visibility @public`.

## Values and control flow

- Write `0u64`, `true`, `"hello"`, `'a'` and `[1u8 2u8]`. Use
  `{left right}` for a tuple and `{name: value}` for a labelled record.
  Separate arguments with spaces. The type fixes the order of fields.
- Call `U64.add(a b)` and `Equatable.equal(a b)`. Calls take parentheses.
  Use a type's member or an imported function. A module name never grants
  access to a private declaration.
- Bind immutable values with `let name be expression endlet`. A refutable
  pattern needs an alternate path that leaves the current routine. Use
  `match` with exhaustive `case` arms and `endmatch` to produce a value.
  An `if` used for early return ends in `endif`.
- Declare nominal alternatives with `type`, one `case` per alternative
  and `endtype`. For a wrapper with fields, construct and decompose the
  named type, as [Summary](../examples/word-stats/src/stats/count.vib) does.
- Prefer `Iter.fold` with an explicit accumulator for a traversal. Literal
  tuples and function parameters must agree on element types. Use a tail
  call when a traversal needs to stop early.

## Procedures and authority

An `fn` returns a value. Calling a `proc` creates a plan. A procedure
uses `await` to run a plan, and each await executes it. Pass the grant
explicitly as a parameter. At a binary entry, the grant's parameter path
must match a binding in the project. Its provider selects the resource,
its policy confines the allowed actions and its `after` dependencies order
startup. Handle a missing optional grant as `Option.none()`. A missing
required grant prevents entry.

Keep failures in the type. A precondition with no alternate result
requires static discharge. Use a checked operation or an explicit
`else` result when the caller cannot establish the precondition.
See [the contracts guide](https://github.com/nahharris/vibra/blob/main/docs/manual/contracts.md)
for examples and limits.
