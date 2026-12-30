# Projects and tests

A project starts with `project.vibon`, a VIBON record tagged `@project.v2`.
It names the package and version, lists targets, and maps dependency names
to local dependency records. Start from [hello's manifest](../../examples/hello/project.vibon)
for a library or [gate's manifest](../../examples/gate/project.vibon) for a program.

This is a complete library manifest. The target root contains the library
modules, and `[=]` is the empty dependency dictionary.

```vibon
{
  format = @project.v2
  package = {name = "hello" version = "0.1.0"}
  targets = [{name = @hello kind = @lib root = "src/hello"}]
  dependencies = [=]
}
```

## Modules and local libraries

A target gives a name atom, a kind such as `@lib` or `@bin`, and a source
root. File paths under the root determine module names. In the hello target,
`src/hello/greeting.vib` is `@hello.greeting`. Imports can bring a module
or a declaration into scope using its final name. Import
`@hello.greeting` to use `greeting.message`, or
`@std.fs.RelativePath` to use `RelativePath`. Publish declarations with
`visibility @public` when other modules need to access them. Keep imports
acyclic and spell path components with their declared case.

A local dependency binds a library name to a project path. The gate imports
`@gatePure.metric` from the separate `gatePure` library in `gate-pure`.
Each project has its own targets and manifest. Use this pattern to move pure,
reusable logic out of an application. Check both manifests when an import
into a dependency fails. Registry acquisition and dependency locking beyond
local inputs are outside this version. [Projects and packages](../spec/04-programs-and-packages.md)

VIBON is the data format for manifests, policies, and typed values used by
tools. It uses whitespace-separated values and atom tags such as
`@project.v2`. Records use named fields and dictionaries use key-value
entries. Edit the manifest directly in this version and run `vibra check`
to validate it. The `project` subcommands remain unavailable.

## Run a binary

`vibra run @target -- arg1 arg2` checks the named binary, acquires its
grants, and runs the entry on the reference interpreter. With one binary
target you may omit its name. See [effects and grants](effects.md) for how
entry parameters are bound.

The gate walkthrough below uses the real directory adapter on Windows.
Work from a disposable copy of `examples/gate`. These commands assume the
copy's root is your current directory and `vibra` is on PATH. Use a shell
without `GATE_METRICS` set for this run.

```powershell
New-Item -ItemType Directory -Path notes, logs
Set-Content -Path notes/a.txt -Value 'one', 'two'
& vibra check
& vibra approve '@gate'
& vibra run '@gate' -- notes
```

The program displays one note with two lines and writes `logs/gate.log`.
The checked-in approval covers the example's target. If a change to an
approval-covered input makes it stale, review the preview before installing
a new approval. Use JSON output to inspect the application exit code,
startup, and completed host calls separately. [Tooling](tooling.md)

## Build a native executable

Use `vibra build` to compile a project with one binary target. If the
project declares several binaries, name one, as in `vibra build @app`.
The command checks that target and prints the executable's path relative
to the project root. It does not run the program. Use `vibra run` to
execute on the interpreter without a native linker.

### Set up the build tools

Vibra builds for the current host. You can spell out the same host
with `--target`, for example `vibra build @app --target x86_64-pc-windows-msvc`
on Windows. A different triple gives `@tool.unsupportedTarget`.

| Host | Triple | Required system tools |
| --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | MSVC 14.52.37025 and Windows SDK 10.0.26100.0 |
| Linux x86-64 | `x86_64-unknown-linux-gnu` | Ubuntu cc 15.2.0, GNU ld 2.46 and glibc 2.43 development files |
| macOS arm64 | `aarch64-apple-darwin` | Apple clang 21.0.0, ld-1267 and macOS SDK 26.5 |

The [installed profile](../../crates/vibra-build/src/profile.rs) checks
the exact version strings, including the compiler build. The CLI also
needs the matching runtime archive and its digest. On Windows, Vibra
passes `/Brepro` to the linker and records that option in the manifest.
Use the manifest's `artifactIdentity` to compare executables. The PE
timestamp fields are unreliable as build dates.

If you have a [native build package](getting-started.md#install-a-native-build-package),
run `vibra-install --requirements` from the extracted package to read
the exact versions for your host. Once installed, skip to
[Build and launch a program](#build-and-launch-a-program).

If you're working from source, run these commands from a fresh repository checkout with
Python 3 available. Use `python3` on systems where that is its name.

```text
cargo build --locked -p vibra-cli --bin vibra --bin vibra-dev
cargo build --locked -p vibra-nexus-bridge --target-dir target/nexus-system
python crates/vibra-build/package_archive.py target/nexus-system/debug target/debug
```

The packaging command creates a new platform directory under
`target/debug/vibra-toolchain`. It refuses to overwrite an existing
installation. Keep that directory beside the CLI when you move it.
If you put a symbolic link to the CLI on your PATH, leave the toolchain
beside the original executable.
Put the checkout's `target/debug` on your PATH for the example below.

### Build and launch a program

Make a working copy of the [one-binary project](../../conformance/cases/TOOL/V2-TOOL-build-default/tree).
Its entry returns exit code 0. In PowerShell, from the copy's root, run

```powershell
$build = vibra --format json build '@app' | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $build.result -ne '@command.ok' -or
    -not $build.limits.complete) {
  $build.diagnostics
  throw 'Build failed'
}
$program = Join-Path $PWD $build.payload.executable
& $program
$LASTEXITCODE
```

The executable and `program.build.vibon` share a generation directory
under `.vibra-build`. Leave that output directory separate from source
roots and dependencies. The executable runs on its own. The manifest
records the full workspace revision, evidence for the chosen entry and
its dependencies, and the tool versions. In the [JSON result](../spec/05-tooling.md#build-results),
`semanticIdentity` identifies the portable inputs and `artifactIdentity`
identifies the exact executable bytes.

A later build of the same target and platform can retire an older path.
Vibra keeps the current and previous generations and waits for active
[readers](../spec/05-tooling.md#reader-lifetime-and-retirement) before
removing older ones. A path saved in a script does not hold a generation.
If you need a lasting copy, copy both files before allowing another
build to start, or use a reader that holds the generation while copying.
After a failure, check the diagnostics and retry. An old program left on
disk cannot tell you whether this attempt succeeded.

## Write and select tests

Each test starts with 100,000,000 reductions. Evaluating a checked expression
costs one, including each visit in a loop. A test-world operation costs 1,024
more, plus one per byte delivered or returned. For example, writing `"é"`
costs 1,026 beyond evaluating the expressions. A typed error costs only
1,024. Resource names do not count.

If the next charge would exceed the budget, the item ends as
`@test.exhausted` with `@tool.limitExceeded`. The command lists
`testReductions` in `limits.reached` and reports an incomplete run.
Later tests still run with their own budgets.

Place test modules under `tests/`. A declaration opens with
`test "name"`, includes a `do` body, and ends with `endtest`. Import
`@std.assert` and pass expected before actual to `assert.equal`. Use
`vibra test` for the suite or quote a full selector as one shell argument.
For the hello project, the PowerShell form is:

```powershell
& vibra test '@tests.greeting."greets by name"'
```

Here is the selected test from `tests/greeting.vib`. It constructs a
named greeting and compares the rendered text with the expectation.

```vibra
use @std.assert

use @hello.greeting

test "greets by name" {}
  do
    (
      assert.equal
      "Hello, Ada!"
      (greeting.message (greeting.Greeting.named name = "Ada"))
    )
endtest
```

You can store an assertion in a local or pass it to a helper. For example,
after `let check: (Fn {Bool} Void) = assert.true`, a failing
`(check false)` points to that call and names `assert.true`.

Tests run on the interpreter. Selected tests are checked before execution
and each test runs in a fresh fake world. When testing operations, receive
a `TestWorld` parameter and declare the effects the test uses. Populate
its fixtures, pass the resulting grants to the unit under test, and assert
on observations such as output, file contents, or typed errors. An empty
file path or a file that would also be a parent directory ends that test
with `@test.conflictingFixture` at the `await`. The next test still runs in
its own world. See the [fixture example](../../conformance/cases/RUNTIME/V2-RUNTIME-test-world-fixtures/tree/tests/run.vib).
The gate
tests cover the metrics grant present and absent, reader denial, shared
limits, and the usage error. [Hello tests](../../examples/hello/tests/greeting.vib),
[gate tests](../../examples/gate/tests/main.vib)

An `interpret` conformance case needs a result type that satisfies
`Encodable`. A record containing a function makes the request invalid
before the function runs. If an interface such as `Any` hides a callable,
plan or grant, even inside a collection, observation fails at run time
with `@tool.unsupportedValue`. An `assert.equal` that encounters such a
value reports an observation failure without showing either operand.
