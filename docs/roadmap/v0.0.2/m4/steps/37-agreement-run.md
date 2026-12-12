# Step 37: agreement-run

Kind: evidence. The registered commands are run at the freeze commit, on
each platform, and their whole output is recorded with the verdict. The
step changes no code and decides nothing the registration did not state.
Depends on: 36.
Crates: none.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m4/evidence/agreement-registration.md`,
  which step 36 writes.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `.github/workflows/ci.yml:114` | `run: cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | the corpus run, one of the registered commands |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/agreement-run.md`
- `docs/roadmap/v0.0.2/m4/evidence/runs/`

## Ordered tasks

1. On Windows, at the freeze commit, in a clean checkout: run each
   registered command, one at a time, and keep its whole output, its
   status, its wall time, and the machine's description.
2. On Linux and on macOS: the same, from the CI runs of the freeze
   commit, with their links and the lines that print a reason.
3. Write the verdict by the registration's own statement of agreement
   and failure: `agrees` or `differs`, with the first difference. A
   command that could not run is a failure, not an omission.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| the three executors agree | positive | the output of `differential::slice_agrees` on Windows | 45 lines, nine of the interpreter and eighteen of each other executor, each agreeing with its expectation; none `NOT RUN` | M4 README, "Exit evidence" |
| no operation is submitted twice | positive | the output of the submission tests | pass, with the dispatch counts | M4 README, "Exit evidence" |
| the inventories hold | positive | the output of the inventory tests and the runner | pass; the runner's executor lines | M4 README, "Exit evidence" |
| the other platforms say what they did not run | positive | the CI output on Linux and macOS | the interpreter and stepper lines pass; each native line prints its reason | architecture, section 4 |
| the run is at the freeze | negative | the commit of each recorded run | the freeze commit | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: exits 0, after the registered commands, which the registration
lists and this step runs as written.

## Stays unavailable

Nothing changes.

## Excluded

Rerunning to obtain a different result; a fix, which reopens step 35 and
a new registration.

## Completion evidence

- [ ] The record holds every command's output and status, per platform.
- [ ] The verdict is written by the registration's rule.
