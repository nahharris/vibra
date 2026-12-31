---
name: vibra-toolchain
description: Install or use the Vibra v0.0.3 CLI for checking, testing, interpreting, querying, editing and building native programs. Use for project layout, command selection, approvals, JSON diagnostic handling or build prerequisites.
---

# Vibra toolchain

Start with `vibra --format json help`. Check `toolVersion` and the
`payload.capabilities` rows for this installation. The earlier v0.0.1
binaries accept a retired source syntax.

## Choose the installation

For native builds use the package matching Windows x64, Linux x86-64
or macOS arm64. Verify its checksum, unpack it and inspect
`vibra-install --requirements` before choosing a fresh destination.
Keep the CLI and its `vibra-toolchain` directory together. The installer
does not supply an SDK or install external tools. See the
[installation guide](https://github.com/nahharris/vibra/blob/main/docs/manual/getting-started.md).

For work on the compiler itself, use the repository's pinned Rust toolchain.
`cargo build --locked -p vibra-cli` produces a development CLI in
`target/debug`. A standalone CLI can run, test and evaluate source
without a linker. A native build also needs the matching system archive
and pin.

## Start a project

Use a `project.vibon` file like the one in `examples/hello`.

```vibon
{
  format = @project.v2
  package = {name = "hello" version = "0.1.0"}
  targets = [{name = @hello kind = @lib root = "src/hello"}]
  dependencies = [=]
}
```

The module `src/hello/greeting.vib` is `@hello.greeting`. A file
`tests/greeting.vib` can import its public declarations.

```vibra
use @std.assert

use @hello.greeting

test "greets the world" {}
  do
    (assert.equal "Hello, world!" (greeting.message (greeting.Greeting.world)))
endtest

test "greets by name" {}
  do
    (
      assert.equal
      "Hello, Ada!"
      (greeting.message (greeting.Greeting.named name = "Ada"))
    )
endtest
```

A binary target uses `kind: @bin`, an entry, an effect ceiling and grant
bindings. Local path dependencies belong in the project's dependency map.
See [the example binary and library](../vibra-language/examples/word-stats).

## Check a change

Put `--format json` and `--workspace PATH` before the command. The
workspace defaults to the current directory. Run these commands in
the hello project when permitted by its validation policy.

```sh
vibra fmt src/hello/greeting.vib
vibra --format json check
vibra test '@tests.greeting."greets the world"'
vibra test
```

Preview formatting and edits before writing. Review the project, file
paths and authority changes. For a revision-bound write, pass the
preview's `workspaceRevision` through `--expect-revision`. Respect the
project's existing approval pin. A stale approval requires review.

The first operand of `assert.equal` is the expected value. Each test runs
in its own state. Use the test world for deterministic effects. Report
which commands ran, their outcomes and any coverage gaps.

## Build a binary

Run `vibra --format json build @app` in a project with an `@app` binary.
Check the command result before using the returned path. A successful
build supplies an executable and manifest together under one generation.
Use the returned path promptly. Only the current and previous selections
are retained once readers finish. A failed attempt supplies no usable
pair. Keep the manifest with the product for verification. The executable
can run on a compatible host without the compiler or sidecar.

See [the CLI reference](references/cli.md) for command groups, errors and
how to read structured results.
