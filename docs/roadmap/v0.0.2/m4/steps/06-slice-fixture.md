# Step 06: slice-fixture

Kind: vertical. The slice as cases of the corpus, with expectations
written by hand from the chapters, passing on the interpreter before any
native step exists. These nine cases are what the three executors are
later compared on; nothing after this step may change an expectation to
make an executor pass.
Depends on: 04.
Crates: `conformance`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q10, Q12, Q14;
  [architecture](../architecture.md) section 2, "The slice", and section 4;
  [02 Guards](../../../../spec/02-type-system.md#guards);
  [06 Cold plans](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity);
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Audit trace](../../../../spec/06-runtime.md#audit-trace);
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `conformance/cases/RUNTIME/V2-RUNTIME-run-reads-note/case.toml:1` | `id = "V2-RUNTIME-run-reads-note"` | the model: a tree, a project with a recipe, a world, one `@targetRun.v2` expectation |
| `stdlib/src/std/fs.vib:150` | `interface DirReadText` | the interface of the slice's one operation |
| `stdlib/src/std/fs.vib:44` | `type RelativePath of List(Str)` | the wrapper whose invariant uses `fs.validNames` |
| `stdlib/src/std/process.vib:4` | `type ExitCode of U8` | the entry's result |
| `crates/vibra-conformance/src/workspace_run.rs:33` | `pub struct WorkspaceRunHandler` | the handler the cases run under |

## Files owned

- the nine case directories of the matrix below, under
  `conformance/cases/RUNTIME/`
- `conformance/native-parity.tsv`

## Ordered tasks

1. Write one program, varied per case only where the case says. Its
   shape: a `fn` with a bare `requires` on its `U8` parameter, called with
   a literal that discharges it; a `proc readOnce` that takes the
   directory grant, a `RelativePath`, and a `Bool`, with
   `requires wanted else ExitCode(7u8)`, and awaits the read; `main`, which
   takes the leaf, builds the path from a list of names, builds the plan
   of `readOnce` once, and awaits it twice. Invariant: every form the
   program uses is listed in the report, with the name the lowering will
   give it; a form the architecture's slice table lacks is reported before
   the step merges.
2. Write each expectation by hand from chapters 04 and 06: the result, the
   code, the two streams, the startup record, and the audit trace with its
   ordinals and parents. Invariant: no expectation is copied from a run;
   the report says, per case, which sentence fixes each ordinal.
3. Add one `active` row per case to `conformance/rules.tsv` and one row
   per case to the parity inventory, every cell pending.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a guard with a consequence | the entry guard true and false; the exit guard true and false |
| a plan awaited twice | two awaits in sequence; the second in tail position; against: a plan built and never awaited gives no event |
| startup | a bound leaf; an absent optional leaf; against: a refused required leaf |
| a typed failure | a missing file; an invalid path, which makes no request |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-RUNTIME-slice-reads-twice` | positive | the program; a world with the file | `ok`, code 0; one startup acquisition; two read events with distinct ordinals and the entry as parent | 06 Cold plans and invocation identity |
| `V2-RUNTIME-slice-tail-await` | positive | the second await as `return await plan` inside a procedure that is itself awaited | the trace's parents are those of the awaiting bodies | 06 Audit trace |
| `V2-RUNTIME-slice-guard-refuses` | negative | `wanted` false at both awaits | the code is the consequence's, 7; no read event; no trap | 02 Guards with `else` |
| `V2-RUNTIME-slice-exit-guard-replaces` | negative | an `ensures … else ExitCode(9u8)` that the candidate fails | code 9; the reads happened; the consequence is not checked again | 02 Guards with `else` |
| `V2-RUNTIME-slice-file-missing` | negative | a world without the file | the typed error reaches `main`, which returns its code; one event with the error | 06 Host calls |
| `V2-RUNTIME-slice-invalid-path` | negative | a path with the name `..` | the construction's failure is returned as a code; no request, no event | 06 Compiler intrinsic registry |
| `V2-RUNTIME-slice-required-refused` | negative | a world that refuses the required leaf | failed startup; the entry does not run; the startup record names the leaf | 06: "After startup the launcher builds the entry's plan and runs it under the same contract and authority rules as any procedure." |
| `V2-RUNTIME-slice-optional-absent` | positive | the leaf optional, absent in the world | the entry receives `none` and returns its code; no read event | 04 Startup order |
| `V2-RUNTIME-slice-limit-exact` | positive | an invocation limit of exactly two on the leaf | both reads succeed; a third dispatch would be refused, so a duplicate is visible | 06 Host calls |

## Diagnostics and schema changes

None.

## Validation

```powershell
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo test --locked --offline -p vibra-conformance --all-features
git diff --check
```

Read: all exit 0; the runner's `interpreterV2` count grows by nine and
nothing else changes. Platforms: the three, every row.

## Stays unavailable

The stepper and native executors: every new parity cell is pending.

## Excluded

Any native code; a second expectation per case; a case for a form outside
the slice.

## Completion evidence

- [ ] Nine cases pass on the interpreter, and each fails when its
      expectation is changed in one field.
- [ ] The report lists every checked form the program uses, and for each
      case the sentences its expectation was written from.
- [ ] The validation commands exit 0.
