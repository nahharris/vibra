# Getting started

Build the CLI from the repository checkout with the pinned Rust toolchain, then point it at the hello library. The v0.0.1 release binaries use the earlier syntax.

```powershell
cargo build --locked -p vibra-cli
$Vibra = Resolve-Path target/debug/vibra.exe
& $Vibra --workspace examples/hello check
& $Vibra --workspace examples/hello test
```

The commands check the library and its tests, then run the two greeting tests on the interpreter. On Unix, use `target/debug/vibra` in place of the PowerShell invocation. In the following chapters, `vibra` means this binary on your PATH.

The hello project declares a library. To build a native program, use a
binary target and a CLI packaged with the system runtime for your host.
See [Build a native executable](projects.md#build-a-native-executable)
for a small program and the additional setup.

## Read the project

Open `src/hello/greeting.vib`. The type declares two ways to make a greeting,
and the function turns each one into text.

```vibra
type Greeting
  case world
  case named {name: Str}
  visibility @public
endtype

fn message
  takes {greeting: Greeting}
  returns text: Str
  visibility @public
  do
    return match greeting
      case Greeting.world()
        "Hello, world!"
      case Greeting.named(name: name)
        Str.concat("Hello, " Str.concat(name "!"))
    endmatch
endfn
```

`Greeting.named(name: "Ada")` constructs a value. The corresponding
`case` extracts its `name` field. The checker requires the match to cover
both cases.

- [project.vibon](../../examples/hello/project.vibon) declares package `hello`, a library target rooted at `src/hello`, and no dependencies.
- [greeting.vib](../../examples/hello/src/hello/greeting.vib) defines a public `Greeting` type with two cases. The public `message` function matches both cases and returns a string.
- [tests/greeting.vib](../../examples/hello/tests/greeting.vib) imports the library and `@std.assert`, then checks the rendered greeting for each case.

From the project directory, preview canonical formatting with `vibra fmt src/hello/greeting.vib`. Add `--write` to apply it. Try changing one expected greeting in a copy of the project, then run `vibra --format json test` to see how a failure reports expected and actual values. Restore the expectation and run the tests before moving on.

A module lives in one `.vib` file and gets its name from its path. The hello test imports the module with `use @hello.greeting enduse` and calls `greeting.message(...)`. A source file starts with imports or declarations. The project manifest is VIBON data in a separate `.vibon` file.

Continue with [values and control flow](language.md) or [projects and testing](projects.md).
