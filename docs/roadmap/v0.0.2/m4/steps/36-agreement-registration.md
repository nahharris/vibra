# Step 36: agreement-registration

Kind: evidence. The exit's run is registered before it is made: the
commit, the commands, the cases, the quotas, the machine for each
platform, what counts as agreement, and what would count as failure.
After this step nothing under `crates`, `stdlib`, or `conformance`
changes until the run is recorded.
Depends on: 35.
Crates: none.

## Prerequisites

- Read: the milestone's [README](../README.md), "Exit evidence";
  [questions](../spec-questions.md) Q1, Q9, Q12, Q19;
  [architecture](../architecture.md) section 4;
  [execution model](../../../execution.md).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `.github/workflows/ci.yml:43` | `os: [ubuntu-latest, windows-latest, macos-latest]` | the three platforms a registered command runs on |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/agreement-registration.md`

## Ordered tasks

1. Write the registration: the freeze commit; the nine case ids; the
   three executors and the quotas each is run at, the interpreter once
   and the other two at both; the commands, each a single `cargo`
   invocation, in order, with the profile and the target directories; the
   expected output of `differential::slice_agrees`, 45 lines, and its
   form; the tests that show no operation is
   submitted twice; the inventory tests; and for each of Windows, Linux,
   and macOS, which commands run and which print a reason.
2. State agreement: every document agrees with its case's expectation
   under the comparison of Q1, on each executor at each of its quotas, on
   Windows; on Linux and macOS the interpreter and the stepper do, and
   the eighteen native lines print their reason. State failure: any
   difference, any `NOT RUN` on Windows, any change under the frozen
   directories.
3. State the bounds, which are only what the code decides: nine builds,
   eighteen runs of an executable, 45 lines, and the greatest size of a
   document. Record beside them, as information and as no bound, the
   wall time and peak memory that earlier steps measured, with the profile
   and the conditions of the measurement (Windows, the dev profile, the
   machine); the run of step 37 measures each registered command. Invariant: no bound of the registration can
   fail on a slower machine with no change of code.
4. State the non-claims: one slice; one platform's executable; MSVC
   tools present; no `build` command; no reproducible executable; no
   claim for any row the gap inventory marks.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| the registration is complete | positive | the document | a commit, commands, cases, quotas, platforms, agreement, failure, non-claims | M4 README, "Exit evidence" |
| every command is a guide's | negative | each command against the validation blocks of steps 27, 31, 32, and 33 | each appears in one of them; none is new | execution model |
| no bound measures the machine | negative | the bounds of the registration | each is a count or a size the code decides; a time or a memory figure appears only as recorded information with its conditions | architecture, section 6, risk 6 |
| the freeze holds | negative | `git diff --stat` of the frozen directories between the freeze commit and this step's commit | empty | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: exits 0. Platforms: none; the step writes a document.

## Stays unavailable

The recorded agreement.

## Excluded

Running a registered command.

## Completion evidence

- [ ] The registration names the freeze commit and is merged before any
      registered command runs.
