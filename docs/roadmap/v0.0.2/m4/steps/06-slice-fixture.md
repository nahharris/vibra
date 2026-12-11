# Step 06: slice-fixture

Kind: vertical. The slice as cases of the corpus, passing on the
interpreter before any native step exists. Each field of an expectation is
either derived by hand from a chapter sentence or computed by a named
function that a test runs again over the case's inputs. These nine cases
are what the three executors are later compared on; nothing after this
step may change an expectation to make an executor pass.
Depends on: 04.
Crates: `conformance`, `vibra-workspace` (one test).

## Prerequisites

- Read: [questions](../spec-questions.md) Q1, Q10, Q12, Q13, Q14;
  [architecture](../architecture.md) section 2, "The slice", section 4,
  and risk 5;
  [02 Guards](../../../../spec/02-type-system.md#guards);
  [04 Startup order](../../../../spec/04-programs-and-packages.md#startup-order);
  [06 Cold plans](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity);
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Audit trace](../../../../spec/06-runtime.md#audit-trace);
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `conformance/cases/RUNTIME/V2-RUNTIME-run-reads-note/case.toml:1` | `id = "V2-RUNTIME-run-reads-note"` | the model: a tree, a project whose directory leaf is an `@argumentPath` of an `@args` leaf, a world, one `@targetRun.v2` expectation |
| `conformance/cases/CONTRACT/V2-CONTRACT-bare-requires-unproved/case.toml:1` | `id = "V2-CONTRACT-bare-requires-unproved"` | the checker's rejection of a bare `requires` no rule discharges; the fixture's bare guard is its accepted twin |
| `stdlib/src/std/fs.vib:150` | `interface DirReadText` | the interface of the slice's one operation |
| `stdlib/src/std/fs.vib:44` | `type RelativePath of List(Str)` | the wrapper whose invariant uses `fs.validNames` |
| `stdlib/src/std/process.vib:4` | `type ExitCode of U8` | the entry's result |
| `crates/vibra-conformance/src/workspace_run.rs:33` | `pub struct WorkspaceRunHandler` | the handler the cases run under |
| `crates/vibra-workspace/src/revision.rs:203` | `pub fn workspace_revision(` | computes `auditTrace.revision` |
| `crates/vibra-host/src/trace.rs:112` | `pub fn seed(&self, module: &str, kind: &str, name: &str) -> String {` | computes every `seed` of a library type or interface |
| `crates/vibra-host/src/policy.rs:1060` | `pub fn hash(policy: &Policy) -> String {` | computes every policy hash |
| `crates/vibra-host/src/world.rs:51` | `pub const DRIVER_VERSION: &str = "0.0.2";` | the version a world's driver declares |
| `crates/vibra-workspace/tests/it/main.rs:1` | `//!` | the test list the recomputing test joins |

## Files owned

- the nine case directories of the matrix below, under
  `conformance/cases/RUNTIME/`
- `conformance/rules.tsv`
- `conformance/native-parity.tsv`
- `crates/vibra-workspace/tests/it/slice_fields.rs`
- `crates/vibra-workspace/tests/it/main.rs`

## Ordered tasks

1. Write one program, varied per case only where the case says. Its
   shape: a `fn` with a bare `requires` on its `U8` parameter, called with
   a literal that discharges it; a `proc readOnce` that takes the
   directory grant, a `RelativePath`, and a `Bool`, with
   `requires wanted else ExitCode(7u8)`, and awaits the read; `main`, which
   takes the arguments leaf and the directory leaf, builds the path from a
   list of names, builds the plan of `readOnce` once, and awaits it twice.
   The project binds two leaves: `@args`, an `@host.env.args` recipe, and
   the directory, an `@host.fs.directory` recipe whose resource is
   `@argumentPath` at index 0 of `@args`; the world's arguments name the
   directory. `main` names only `DirReadText` in its row. Invariant: every
   form the program uses is listed in the report, with the name the
   lowering will give it; a form the architecture's slice table lacks is
   reported before the step merges.
2. Write each expectation. A field is obtained in exactly one of two ways:

   | Field of the `@targetRun.v2` document | Obtained |
   | --- | --- |
   | `result`, `applicationCode`, `stdout`, `stderr` | by hand: 06 Entry outcome |
   | `startup`: each binding, its status, a failure's `code` and fields | by hand: 04 Startup order |
   | each event's kind, `invocation`, `parent`, `phase`, `op`, binding, status, `args`, `result`, the order of events, a grant's `issuedBy` and `root` | by hand: 06 Audit trace; 06 Cold plans and invocation identity; 06 Host calls |
   | an event's `origin` | by hand: the offsets of the `await` in the case's source |
   | `target`, `redaction`, `drivers` | by hand: the project, and the version the world driver declares |
   | `auditTrace.revision` | computed: `workspace_revision` over the case's tree |
   | every `seed`, in a `typeInfo` and in a grant's `rights` | computed: `StdlibIdentity::seed` |
   | every policy hash: a key of `policies`, a grant's `policy` | computed: `vibra_host::policy::hash` of the recipe's policy |

   A failure's `message` is not compared and is written for a person.
   Invariant: no field is copied from a run of the program; the report
   gives, per case and per hand-derived field, the sentence that fixes it.
3. `slice_fields.rs`: for each of the nine cases, decode the expectation
   and recompute the three computed kinds from the case's tree, project,
   and world, without running the program; every occurrence in the
   document equals the recomputed value. Invariant: the test names the
   three functions of the table and no other source of a value.
4. Add one `active` row per case to `conformance/rules.tsv` and one row
   per case to the parity inventory, every cell pending.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a guard with a consequence | the entry guard true and false; the exit guard true and false |
| a plan awaited twice | two awaits in sequence; the second in tail position; against: a plan built and never awaited gives no event |
| startup | two leaves bound in order, the second from the first's startup read; an absent optional leaf; against: a required leaf refused after the first was acquired |
| ordinals | the startup read is invocation 1 and the entry 2; against: an expectation that numbers the entry 1 fails on the interpreter |
| a typed failure | a missing file; an invalid path, which makes no request |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-RUNTIME-slice-reads-twice` | positive | the program; a world with the file | `ok`, code 0; two acquisitions and the startup read, invocation 1; the entry is invocation 2; each awaited plan takes the next ordinal and its read the one after, with that plan's invocation as parent: two read events, at ordinals 4 and 6, with parents 3 and 5 | 06: "The startup reads of the recipes come first, in processing order, each an invocation with no parent; the launcher's run of the entry's plan is the next invocation" |
| `V2-RUNTIME-slice-tail-await` | positive | the second await as `return await plan` inside a procedure that is itself awaited | the trace's parents are those of the awaiting bodies | 06 Audit trace |
| `V2-RUNTIME-slice-guard-refuses` | negative | `wanted` false at both awaits | the code is the consequence's, 7; the startup read and no read of the file; no trap | 02 Guards with `else` |
| `V2-RUNTIME-slice-exit-guard-replaces` | negative | an `ensures … else ExitCode(9u8)` that the candidate fails | code 9; the reads happened; the consequence is not checked again | 02 Guards with `else` |
| `V2-RUNTIME-slice-file-missing` | negative | a world without the file | the typed error reaches `main`, which returns its code; one event with the error | 06 Host calls |
| `V2-RUNTIME-slice-invalid-path` | negative | a path with the name `..` | the construction's failure is returned as a code; no request for the file, no event of the entry | 06 Compiler intrinsic registry |
| `V2-RUNTIME-slice-required-refused` | negative | a world whose arguments name a directory it does not hold | failed startup; the startup read happened; the entry does not run; the record names the directory leaf with its failure, and the arguments leaf as released | 06: "After startup the launcher builds the entry's plan and runs it under the same contract and authority rules as any procedure." |
| `V2-RUNTIME-slice-optional-absent` | positive | the directory leaf optional, absent in the world | the entry receives `none` and returns its code; no read of the file | 04 Startup order |
| `V2-RUNTIME-slice-limit-exact` | positive | an invocation limit of exactly two on the directory leaf | both reads succeed; a third dispatch would be refused, so a duplicate is visible | 06 Host calls |
| `ATK-slice-computed-fields` | negative | the nine expectations against the three functions over each case's inputs; then a copy of one expectation with one seed, one policy hash, and the revision changed in turn | every computed field equals its function's value; each change is reported by its field | 06: "Expected results MUST be written from this specification and MUST NOT be regenerated from a backend's output." |

## Diagnostics and schema changes

None.

## Validation

```powershell
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo test --locked --offline -p vibra-conformance --all-features
cargo test --locked --offline -p vibra-workspace --all-features slice_fields
git diff --check
```

Read: all exit 0; the runner's `interpreterV2` count grows by nine and
nothing else changes. Platforms: the three, every row.

## Stays unavailable

The stepper and native executors: every new parity cell is pending.

## Excluded

Any native code; a second expectation per case; a case for a form outside
the slice; a new case for an unproved bare `requires`, which the corpus
holds.

## Completion evidence

- [ ] Nine cases pass on the interpreter, and each fails when its
      expectation is changed in one field.
- [ ] The report lists every checked form the program uses, and for each
      case and each hand-derived field the sentence it was written from.
- [ ] The `ATK-` row was seen to fail with one computed field changed.
- [ ] The validation commands exit 0.
