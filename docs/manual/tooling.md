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
