---
name: vibra-language
description: Write and review Vibra v0.0.3 source files, VIBON projects, tests, contracts and effectful procedures. Use for .vib and .vibon files, type errors, patterns, authority, standard library operations or a request to implement a program in Vibra.
---

# Writing Vibra

Start with the project's `project.vibon` and the closest test. Check
`vibra --format json help` for the installed version. The v0.0.1 syntax
has been retired. Use the current [source guide](references/language.md)
and [library guide](references/stdlib.md).

A function names its inputs and result. Its body is pure. This one
splits the empty case from the nonempty case without indexing.

```vibra
fn first
  takes {values: List(Str)}
  returns value: Option(Str)
  do
    let Option.some(value: {head _}) be Iter.next(values) else
      return Option.none()
    endlet
    return Option.some(value: head)
endfn
```

1. Write a focused test in `tests/`. Import the public declarations it
   uses. Keep ordinary computation in a library, where tests can call it
   without host authority.
2. Write the minimum required signature. Use PascalCase for types,
   camelCase for values, explicit imports, keyword-led declarations and
   typed closers. Use records or variants to model states.
3. Represent expected failure with `Option` or `Result`. Handle every
   variant. A bare contract is a proof obligation.
4. Use a `proc` for a host operation. Name its ceiling in `performs`.
   Pass authority through an entry parameter bound by the binary target.
   A declared effect by itself grants nothing.
5. Preview formatting and inspect JSON diagnostics. Check the whole
   project and run the relevant tests when authorized. Follow any
   project restrictions on where these commands may run.

## Example with a scoped file grant

[Word statistics](examples/word-stats) has a [library](examples/word-stats/src/stats/count.vib),
[six tests](examples/word-stats/tests/count.vib) and a
[binary](examples/word-stats/src/app/main.vib). The [project](examples/word-stats/project.vibon)
binds a read-only directory from argument zero. The next argument names
one immediate child ending in `.txt`. The caller must supply the directory
at startup. The program never receives authority to list or modify it.

Run from the example directory with an existing `notes/sample.txt`.

```sh
vibra check
vibra test
vibra run @app -- notes sample.txt
vibra --format json build @app
```

The interpreter and compiled program use the same argument order.
The compiled program exits 0 after printing the counts, 1 for a read
or write failure, and 2 for an invalid argument list or filename.
A missing required grant can prevent startup before the entry runs.

See [common mistakes](references/pitfalls.md) for focused fixes. For the
full language, see the [manual](https://github.com/nahharris/vibra/tree/main/docs/manual).
