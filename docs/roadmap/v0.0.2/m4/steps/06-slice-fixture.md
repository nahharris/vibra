# Step 06: slice-fixture

Kind: vertical. The slice as cases of the corpus, passing on the
interpreter before any native step exists. Each field of an expectation is
either derived by hand from a chapter sentence or computed by a named
function that a test runs again over the case's inputs, and one seed and
one policy hash of each case are also computed from the chapters'
preimages with SHA-256 alone. These nine cases
are what the three executors are later compared on; nothing after this
step may change an expectation to make an executor pass.
Depends on: 04.
Crates: `conformance`, `vibra-workspace` (two tests).

## Prerequisites

- Read: [questions](../spec-questions.md) Q1, Q10, Q12, Q13, Q14, Q16;
  [architecture](../architecture.md) section 2, "The slice", section 4,
  and risk 5;
  [02 Guards](../../../../spec/02-type-system.md#guards);
  [02 Declared types](../../../../spec/02-type-system.md#declared-types);
  [03 The wire form](../../../../spec/03-effects.md#the-wire-form);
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
| `stdlib/manifest.vibon:3` | `package: {name: "std" version: "0.0.2"}` | the package name and version of a library declaration's anchor, read from the file |
| `crates/vibra-workspace/src/run.rs:259` | `pub fn run_target(` | runs a case under a memory budget the test gives: the measurement of task 4 |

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
   | `target`, `redaction`, `drivers`, an event's `driver` | by hand: the project, and the provider and version the world driver declares |
   | every `format` atom | by hand: the name of the document's schema in chapters 03, 05, and 06 |
   | the value of each `policies` entry: the normalized policy record | by hand: the recipe's policy in the normal form of 03 The wire form |
   | a grant's `rights[].path` | by hand: the operation interface the leaf's row names |
   | `auditTrace.revision` | computed: `workspace_revision` over the case's tree |
   | every `seed`, in a `typeInfo` and in a grant's `rights` | computed: `StdlibIdentity::seed` |
   | every policy hash: a key of `policies`, a grant's `policy` | computed: `vibra_host::policy::hash` of the recipe's policy |

   Two fields have no single chapter sentence fixing one exact text alone:

   - `auditTrace.redaction` is written `@none`: chapter 06 specifies "`@none`,
     or the redaction profile applied", and no redaction profile exists in
     this release, so `@none` is the only value produced.
   - `failure.message` on a refused startup event (in
     `V2-RUNTIME-slice-required-refused`) is written as a human-readable
     string: chapter 06 places `message` outside the contract ("text for a
     person, not part of the contract, and conformance compares the record
     by its fields and its `code` only"), so the field must be a string and
     its wording is free and projected away by comparison.

   Invariant: no field is copied from a run of the program; the report
   gives, per case and per hand-derived field, the sentence that fixes it.
3. `slice_fields.rs`: for each of the nine cases, decode the expectation
   and recompute the three computed kinds from the case's tree, project,
   and world, without running the program; every occurrence in the
   document equals the recomputed value. The three functions are the ones
   the trace writer calls, so a defect of theirs is in the expectation and
   in every executor alike. The test therefore computes, per case, one
   seed and one policy hash a second way, with `sha2` and nothing of
   `vibra-host`:

   - the seed of `DirReadText`: the SHA-256 of the preimage 02 Declared
     types defines, the text `vibraDeclarationIdentityV2`, a zero byte,
     and six byte strings each after its length as a big-endian 64-bit
     integer: the package name and version read from
     `stdlib/manifest.vibon`, `@std.fs`, the empty owner path,
     `@interface`, and `DirReadText`;
   - the hash of the directory leaf's policy: the SHA-256 of the
     canonical bytes of its normalized document, which the test holds as
     one hand-written line, with no prefix bytes, as 03 The wire form
     defines.

   Both are `sha256:` and 64 lower-case hexadecimal digits, and equal the
   function's value and the expectation's. Invariant: the test names the
   three functions of the table, `sha2`, and no other source of a value.
4. The limit of the exhaustion row. `slice_fields.rs` runs
   `V2-RUNTIME-slice-reads-twice` through `run_target` under a memory
   budget of 64 KiB and requires the case's expectation: startup and both
   reads fit, so that under the same limit a file sixteen times as large
   is refused at the read and nowhere earlier. If the case does not end
   `ok` at 64 KiB, the limit is the smallest power of two at which it
   does. The report records the limit, and step 32 states it.
5. Add one `active` row per case to `conformance/rules.tsv` and one row
   per case to the parity inventory, every cell pending.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a guard with a consequence | the entry guard true and false; the exit guard true and false |
| a plan awaited twice | two awaits in sequence; a tail `await` of a host member inside an awaited procedure; the unawaited-plan position (building a plan and leaving it unawaited) is owned by step 17 (`ATK-native-plan-build-inert`) and step 24 rather than these nine cases |
| startup | two leaves bound in order, the second from the first's startup read; an absent optional leaf; against: a required leaf refused after the first was acquired |
| ordinals | the startup read is invocation 1 and the entry 2; against: an expectation that numbers the entry 1 fails on the interpreter |
| a typed failure | a missing file; an invalid path, which makes no request |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-RUNTIME-slice-reads-twice` | positive | the program; a world with the file | `ok`, code 0; two acquisitions and the startup read, invocation 1; the entry is invocation 2; each awaited plan takes the next ordinal and its read the one after, with that plan's invocation as parent: two read events, at ordinals 4 and 6, with parents 3 and 5 | 06: "The startup reads of the recipes come first, in processing order, each an invocation with no parent; the launcher's run of the entry's plan is the next invocation" |
| `V2-RUNTIME-slice-tail-await` | positive | `readOnce` awaits `readDirect`, whose body tail-awaits `DirReadText.read(notes at)` directly (`return await DirReadText.read(notes at)`), while `main` awaits the `readOnce` plan twice | each host read event carries the ordinal of the `readDirect` body that performed the tail `await` as its `parent` (invocations 5 and 8 with parents 4 and 7), rather than `readOnce`'s ordinal (3 and 6) | 06 Audit trace |
| `V2-RUNTIME-slice-guard-refuses` | negative | `wanted` false on the plan; the first `await` returns consequence `7` and `main` returns it before reaching the second `await` | the code is the consequence's, 7; the startup read and no read of the file; no trap | 02 Guards with `else` |
| `V2-RUNTIME-slice-exit-guard-replaces` | negative | an `ensures … else ExitCode(9u8)` that the candidate fails | code 9; the reads happened; the consequence is not checked again | 02 Guards with `else` |
| `V2-RUNTIME-slice-file-missing` | negative | a world without the file | `readOnce` handles `Result.err(error: FsError.notFound())` and returns `ExitCode(3u8)` to `main`; one host event records the `notFound` error | 06 Host calls |
| `V2-RUNTIME-slice-invalid-path` | negative | a path with the name `..` | the construction's failure is returned as a code; no request for the file, no event of the entry | 06 Compiler intrinsic registry |
| `V2-RUNTIME-slice-required-refused` | negative | a world whose arguments name a directory it does not hold | failed startup; the startup read happened; the entry does not run; the record names the directory leaf with its failure, and the arguments leaf as released | 06: "After startup the launcher builds the entry's plan and runs it under the same contract and authority rules as any procedure." |
| `V2-RUNTIME-slice-optional-absent` | positive | the directory leaf optional, absent in the world | the entry receives `none` and returns its code; no read of the file | 04 Startup order |
| `V2-RUNTIME-slice-limit-exact` | positive | an invocation limit of exactly two on the directory leaf | both reads succeed; a third dispatch would be refused, so a duplicate is visible | 06 Host calls |
| the exhaustion limit admits the fixture | positive | `V2-RUNTIME-slice-reads-twice` through `run_target` under the memory budget the report records, 64 KiB unless it does not fit | the case's expectation: `ok`, both reads | 06: "A comparison MUST state the limits and compare like profiles." |
| `ATK-slice-computed-fields` | negative | the nine expectations against the three functions over each case's inputs; per case, the seed of `DirReadText` and the hash of the directory leaf's policy computed from the chapters' preimages with `sha2` alone; then a copy of one expectation with one seed, one policy hash, and the revision changed in turn | every computed field equals its function's value; the two values computed the second way equal both; each change is reported by its field | 06: "Expected results MUST be written from this specification and MUST NOT be regenerated from a backend's output." |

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
- [ ] The `ATK-` row was seen to fail with one computed field changed, and
      with one byte of a hand-written preimage changed.
- [ ] The report records the limit of the exhaustion row and the run that
      fixed it.
- [ ] The validation commands exit 0.
