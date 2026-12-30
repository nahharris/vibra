# Getting started

## Install a native build package

Use a package for the machine where you will build and run your
programs. The package contains the CLI with its standard library, the
system runtime archive and the expected versions of the build tools.
You can install it without Rust or a Vibra source checkout. Install
the [system tools for your host](projects.md#set-up-the-build-tools)
separately. The installer checks their versions before copying files.

Choose the archive and its matching `.sha256` file from the same
release. The examples use the v0.0.3 filenames. Use the tag of the
package you have. Start in the directory containing both files.

### Windows x64

In PowerShell, verify the checksum and extract into a fresh directory.

```powershell
$name = 'vibra-v0.0.3-x86_64-pc-windows-msvc'
$file = "$name.zip"
$digest = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
if ((Get-Content -LiteralPath "$file.sha256" -Raw) -cne "$digest  $file`n") {
    throw 'Package checksum mismatch'
}
if (Test-Path -LiteralPath $name) { throw 'Choose an empty working directory' }
Expand-Archive -LiteralPath $file -DestinationPath . -ErrorAction Stop
& ".\$name\vibra-install.exe" --requirements
```

Check the MSVC and Windows SDK versions. Then install under your user
profile and add the new directory to this shell's search path.

```powershell
$destination = Join-Path $HOME 'Vibra'
& ".\$name\vibra-install.exe" $destination
if ($LASTEXITCODE -ne 0) { throw 'Installation failed' }
$env:Path = "$destination;$env:Path"
vibra --help
```

### Linux x86-64 or macOS arm64

Use the command for your system in a shell. Verify the archive before
extracting it. Stop if the checksum fails.

```sh
# Linux
name=vibra-v0.0.3-x86_64-unknown-linux-gnu
sha256sum -c "$name.tar.gz.sha256"
```

```sh
# macOS
name=vibra-v0.0.3-aarch64-apple-darwin
shasum -a 256 -c "$name.tar.gz.sha256"
```

On either system, unpack into a fresh directory and check the required versions.

```sh
mkdir vibra-package &&
    tar -xzf "$name.tar.gz" -C vibra-package &&
    "./vibra-package/$name/vibra-install" --requirements
```

Once those tools are available, install into a new directory.

```sh
"./vibra-package/$name/vibra-install" "$HOME/Vibra" &&
    export PATH="$HOME/Vibra:$PATH" &&
    vibra --help
```

### Use the installation

The installer leaves existing directories alone. To try a different
version or retry a partial copy, choose a new destination. Keep
`vibra-toolchain` beside the installed CLI. The examples change the
search path for this shell only.

Continue with [Build and launch a program](projects.md#build-and-launch-a-program).
The resulting executable can run on a compatible host without the CLI
or its toolchain directory.

## Work from a source checkout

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
type Greeting = enum {world: {} named: {name: Str}}
  visibility @public
endtype

fn message {greeting: Greeting} text: Str
  visibility @public
  do
    return match greeting
      case (Greeting.world) do
        "Hello, world!"
      endcase
      case (Greeting.named name = name) do
        (Str.concat "Hello, " (Str.concat name "!"))
      endcase
    endmatch
endfn
```

`(Greeting.named name = "Ada")` constructs a value. The corresponding
`case` extracts its `name` field. The checker requires the match to cover
both cases.

- [project.vibon](../../examples/hello/project.vibon) declares package `hello`, a library target rooted at `src/hello`, and no dependencies.
- [greeting.vib](../../examples/hello/src/hello/greeting.vib) defines a public `Greeting` type with two cases. The public `message` function matches both cases and returns a string.
- [tests/greeting.vib](../../examples/hello/tests/greeting.vib) imports the library and `@std.assert`, then checks the rendered greeting for each case.

From the project directory, preview canonical formatting with `vibra fmt src/hello/greeting.vib`. Add `--write` to apply it. Try changing one expected greeting in a copy of the project, then run `vibra --format json test` to see how a failure reports expected and actual values. Restore the expectation and run the tests before moving on.

A module lives in one `.vib` file and gets its name from its path. The hello test imports the module with `use @hello.greeting` and calls `(greeting.message ...)`. A source file starts with imports or declarations. The project manifest is VIBON data in a separate `.vibon` file.

Continue with [values and control flow](language.md) or [projects and testing](projects.md).
