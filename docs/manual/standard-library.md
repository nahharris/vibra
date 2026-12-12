# Standard library

Use the prelude for common types and interfaces. Import other declarations
explicitly with `use`. The syntax card lists the prelude and module names
from your installed toolchain. The standard library source records each
public member's signature. [Generated reference](../reference/README.md),
[standard library source](../../stdlib/src)

| Task | Start with |
| --- | --- |
| Compare and order values | `Equatable`, `Ordered`, and the implementations for the types involved |
| Convert between types | `From` for a total conversion and `TryFrom` for a conversion with an error result |
| Process text and bytes | `Str` for text and `Bytes` for raw bytes. Inspect the relevant type's members for their indexing and failure semantics |
| Traverse a collection | `Iter.fold` to accumulate, `Iter.map` and `Iter.filter` to adapt a source |
| Represent absence or errors | `Option` and `Result` with exhaustive matching or `try` |
| Write a test | `@std.assert` and, for fixtures and grants, `@std.test.TestWorld` |
| Interact with the host | Operation interfaces in `@std.env`, `@std.fs`, `@std.io`, `@std.random`, and `@std.time` |
| Configure authority or return from an entry | Policy types in `@std.policy` and filesystem policy types in `@std.fs`. Import `@std.process.ExitCode` for entry results |

Read the types at the point where values enter your code. Use
`Option` for a lookup that might have no value, and a checked numeric
operation when saturation would conceal an error. Use
`Str.concat(prefix suffix)` for two pieces of text, or nest calls to
combine more pieces. The gate's pure library shows string rendering,
aggregation, and conversion without bringing host authority into those
functions. [Gate pure library](../../examples/gate/gate-pure/src/gatePure)

The fold below starts with `0u64` and adds each item's count. It returns
`0u64` for an empty list. Use the `Item` declaration from the language
chapter.

```vibra
fn total
  takes {items: List(Item)}
  returns sum: U64
  visibility @public
  do
    return Iter.fold(
      items
      0u64
      fn
        takes {gathered: U64 item: Item}
        returns next: U64
        do
          return U64.add(gathered item.count)
      endfn
    )
endfn
```

Use a pure callback with an iterator adapter. If a walk needs host
operations, put the walk in a procedure and await each operation explicitly,
as in the gate's `readNotes`. A matching interface or collection type
determines which iteration operations are available. [Iteration rules](../spec/02-type-system.md#iteration),
[gate tally](../../examples/gate/src/gate/tally.vib)
