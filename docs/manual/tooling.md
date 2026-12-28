# Tooling and repair

Put global options before the command. `--workspace PATH` selects the
project root. `--format json` produces a versioned response suitable for
scripts. When consuming a response, check its result and whether its
observation is complete before treating it as evidence. A limit can leave
an outcome unknown. [Machine contracts](../spec/05-tooling.md#machine-contracts)

| Task | Command |
| --- | --- |
| Check all local targets and tests | `vibra check` |
| Check or lint a specific target | `vibra check @gate`, `vibra lint @gate` |
| Preview or apply canonical formatting | `vibra fmt src/gate/main.vib`, then add `--write` to apply |
| Run tests or an entry point | `vibra test`, `vibra run @gate -- notes` |
| [Build a native executable](projects.md#build-a-native-executable) | `vibra build @gate` |
| Inspect a declaration | `vibra query @gate.tally.readNote --include signature,type,effects` |
| Inspect a target's approval and grant policies | `vibra approve @gate` |
| Read supported commands or checked syntax | `vibra reference commands`, `vibra reference card` |

`vibra reference diagnostics` prints registered diagnostic codes, and
`vibra reference schemas` prints the schemas shipped with the binary.
For a failed check or test, read the diagnostic code, primary span, and any
related spans. In JSON, the test item identifies the selected test and its
failure or execution outcome.

`vibra eval` calls a checked pure module function. Pass one canonical
`@value.v2` document per positional argument with `--arg` and let labelled
parameters take their defaults. The argument's type identity must match its
parameter. Use the runtime value format and the result of inspecting the
function's signature when preparing these inputs. [Eval contract](../spec/05-tooling.md#program-arguments-execution-and-evaluation),
[value encoding](../spec/06-runtime.md#values)

## Get early diagnostic feedback

Use `vibra check @gate --feedback` during an edit if a constant guard
takes too long to evaluate. The checker still checks bare obligations.
When it defers a constant guard with `else`, it reports `@tool.limitExceeded`
at the predicate and lists `feedbackGuardFolds`. This incomplete result
exits unsuccessfully. Run `vibra check @gate` to learn whether evaluation
succeeds or reaches the normal reduction limit.

## Run a temporary native program

With the [source build](projects.md#build-a-native-executable) of the companion executable beside the native toolchain,
run `vibra-dev @gate -- notes` from the project. Omit the target for a
single binary. This executes your code with inherited streams and returns
its exit code. Compiler or launcher failures print to stderr and exit 1.
The local run checks the program and cleans its temporary image on return.
An interruption can leave temporary files. Use `vibra build` when you
need a reusable executable and verified manifest.

To repeat a local run, start `vibra-dev --session @gate` and send one line
at a time. Use `prepare` to check, `interpret` for a fresh interpreter or
`native` for a fresh temporary executable. Execution requires a binary
without grants or arguments. Each JSON reply reports an error or the
revision, whether preparation was reused and the exit code (null for
preparation). Edit files between requests. A failed edit cannot launch
an older program. Close stdin to finish.

On Windows x64 MSVC, a source installation with the [development runtime](../../crates/vibra-build/worker.md)
also accepts `worker`. It writes a private Windows executable for your current
grant-free program, launches a fresh child beside a prebuilt runtime DLL and
cleans up after exit. Once installed, this request needs no external linker.
If the compiler cannot emit the image it reports an error. Use `native` for
the ordinary static link path.
Use it only with trusted local projects and an installation you control.
The command does not make a distributable build. It reports an error
if the package is missing or differs from its pin.

## Command inventory

The v0.0.3 CLI supports 18 of the 24 commands below. Run `vibra --help`
for argument syntax or `vibra --format json help` for the same inventory
with schema IDs. An unavailable command returns exit code 4.
A dash means the command offers no conformance operation or profile.
For example, `approve` works and has its own CLI checks.

| Command | Supported | Operations | Profiles |
| --- | --- | --- | --- |
| `project init` | No | — | — |
| `project inspect` | No | — | — |
| `project add` | No | — | — |
| `project remove` | No | — | — |
| `project sync` | No | — | — |
| `fmt` | Yes | `format` | `toolingV2` |
| `check` | Yes | `workspaceCheck` | `staticV2` |
| `lint` | Yes | `workspaceCheck`, `edit` | `staticV2`, `toolingV2` |
| `test` | Yes | `workspaceTest` | `interpreterV2` |
| `run` | Yes | `workspaceRun` | `interpreterV2` |
| `approve` | Yes | — | — |
| `eval` | Yes | `eval` | `interpreterV2` |
| `build` | Yes | `workspaceBuild` | `nativeV1` |
| `query` | Yes | `query` | `toolingV2` |
| `reference` | Yes | `reference` | `toolingV2` |
| `edit replace` | Yes | `edit` | `toolingV2` |
| `edit insert` | Yes | `edit` | `toolingV2` |
| `edit remove` | Yes | `edit` | `toolingV2` |
| `edit plan` | Yes | `edit` | `toolingV2` |
| `edit rename` | Yes | `edit` | `toolingV2` |
| `edit imports` | Yes | `edit` | `toolingV2` |
| `edit fix` | Yes | `edit` | `toolingV2` |
| `mcp` | No | — | — |
| `help` | Yes | `help` | `toolingV2` |

`vibra reference commands` prints the inventory as VIBON.
The [conformance profiles](../spec/07-diagnostics-and-conformance.md#conformance-profiles)
describe what the test suite checks for each operation. For a native
executable, [install the package for your host](getting-started.md#install-a-native-build-package)
and use [`vibra build`](projects.md#build-a-native-executable). You can
still run, test and evaluate programs without installing a linker.

## Inspect, preview and retest

1. Run the failing test by its exact selector. Read the assertion and
   compare expected with actual.
2. Query the relevant module or declaration for source, type, contracts,
   and effects. For example, run
   `vibra query @gate.tally.readNote --include signature,type,effects`.
3. Preview an edit before writing. The `edit` subcommands support
   replacement, insertion, removal, grouped plans, rename, import
   organization, and an applicable safe fix. For replacement, supply a
   VIBON string containing source suitable for the selected slot.
4. Apply the same operation with `--write` and the preview's
   `--expect-revision DIGEST`. If the snapshot is stale, inspect the
   current source and preview again. Use `--expect-approval DIGEST` on
   supported commands when the workflow requires the approval to stay
   current across the change.
5. Run the selected test again, then check the wider project.

The M3 exit record shows the commands and outcomes for repairing the gate
project. It includes both the passing repair and tests of stale plans and
changed approval evidence. [Repair walkthrough](../roadmap/v0.0.2/m3/exit.md#the-repair-scenario)

Try the preview and apply sequence on a disposable copy of the hello
project. Run this from the copy's root. The preview shows the declaration
and its test references changing together.

```powershell
$preview = vibra --format json edit rename '@hello.greeting.message' greet |
  ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $preview.status -ne 'passed') {
  throw 'Rename preview failed'
}
$preview.payload
```

After reviewing the preview, apply it and rerun the tests.

```powershell
vibra edit rename '@hello.greeting.message' greet --write --expect-revision $preview.workspaceRevision
if ($LASTEXITCODE -ne 0) { throw 'Rename failed' }
vibra test
```

## Review authority changes

`vibra approve @gate` previews the approval for the target. Review the
entry claim, resource bindings, policies, limits, and test evidence. Use
`vibra approve @gate --write` to install the reviewed approval. A revision
precondition ties the write to the preview. A replaced protected test or
changed binding can make an approval stale. Review the new proposal before
renewing it. [Approval identity](../spec/05-tooling.md#snapshot-claim-and-witness-identity)
