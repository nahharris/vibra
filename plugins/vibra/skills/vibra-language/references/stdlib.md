# Standard library lookup

Use the exact declarations shipped with the toolchain. The following
forms occur in the [word statistics example](../examples/word-stats).
Check the [library sources](https://github.com/nahharris/vibra/tree/main/stdlib/src/std)
for other signatures.

| Task | Form | Result |
| --- | --- | --- |
| Take one element and its remainder | `Iter.next(values)` | An option holding a pair |
| Traverse once | `Iter.fold(values initial step)` | Last accumulator, or the initial one for an empty input |
| Count Unicode scalars | `Str.length(text)` | `U64` |
| Access the scalars | `let Str(scalars) be text endlet` | `List(Char)` |
| Detect spaces, tab, CR and LF | `Char.isAsciiWhitespace(scalar)` | `Bool` |
| Concatenate two strings | `Str.concat(left right)` | `Str` |
| Convert a number for display | `From.convert(value)` | The expected type must select the conversion to `Str` |
| Compare sizes | `Ordered.greater(left right)` | `Bool` |
| Read process arguments | `await EnvReadArgs.read(args)` | `Result` containing a list of strings on success |
| Validate path components | `RelativePath([name])` | A checked path inside `Result` |
| Read text through a directory grant | `await DirReadText.read(notes at)` | `Result` containing text on success |
| Print text | `await StdoutText.write(out text)` | `Result(Void IoError)` |

Import host interface and path types explicitly. Check the result of
each awaited operation, even when success has no output. Design the
entry's `ExitCode` mapping so distinct user actions can be explained.

In tests import `@std.assert` and pass the expected value first to
`assert.equal`. The examples cover empty input, a final newline, a final
unterminated line, mixed separators, Unicode and the complete report.
