# Step 44: m3-exit

Kind: evidence. The exit record: every exit clause with its evidence, the
coverage audit over the owner table as the M3 data table of the one audit
engine, the identity and evidence argument, and required coverage 14, the
schema validation of every ending of every command on every platform of
the workflow, the counts of both suites, the platform assumptions of the
publisher, and what stays unavailable.
Depends on: 38, 43.
Crates: `vibra-conformance`, `vibra-cli`, `conformance/cases`.

## Prerequisites

- Read: [M3 README](../README.md) exit evidence; [M2 exit](../../m2/exit.md)
  as the model; [07 Required coverage](../../../../spec/07-diagnostics-and-conformance.md#required-coverage) 14;
  [architecture](../architecture.md) "The principle", sections 2 and 3;
  [questions](../spec-questions.md) Q15, Q16, Q29, Q47, Q54, Q56.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/coverage.rs:1` | `//!` | the one audit engine; M3 adds a data table and one test |
| `crates/vibra-conformance/tests/it/coverage/m2.rs:1` | `//!` | the model of a milestone's data table |
| `crates/vibra-cli/tests/it/support.rs:43` | `pub(crate) fn envelope` | the harness that validates every envelope |
| `crates/vibra-schema/src/envelope.rs:73` | `pub const ALL: [Self; 8]` | every result the ending test must reach |

Proposed: `tests/it/coverage/m3.rs` with `mod m3;` in `coverage.rs`;
`crates/vibra-cli/tests/it/endings.rs`; `docs/roadmap/v0.0.2/m3/exit.md`.

## Files owned

- `crates/vibra-conformance/tests/it/coverage.rs`
- `crates/vibra-conformance/tests/it/coverage/m3.rs`
- `crates/vibra-cli/tests/it/endings.rs`
- `docs/roadmap/v0.0.2/m3/exit.md`
- `docs/roadmap/v0.0.2/m3/README.md`
- `docs/roadmap/v0.0.2/README.md`
- the case directories the audit requires

## Ordered tasks

1. `coverage/m3.rs`: the `Milestone` value of M3 for the engine of
   `coverage.rs`, as `m2.rs` is M2's: the owner table rows whose step
   names M3, the codes the table gives to M3, the chapters, the authority
   document `docs/roadmap/v0.0.2/m3/architecture.md` with its 32 rows, and
   the `unavailable` list equal to M2's two cases, since no M3 form is left
   unavailable. The engine's reader of authority rows accepts the `I`
   prefix of the M3 invariants beside M2's `A`; that is the one change to
   `coverage.rs` beside `mod m3;`. The audit reports every gap at once: a
   case identity the corpus lacks, an `ATK-` test the workspace lacks, a
   code the table gives to M3 that no case expects, an invariant without a
   passing case, an item of coverage 14 without a case or test, a case
   that expects `@tool.unavailable` for any M3 form.
2. `endings.rs`: drives every supported command to every result of the
   result table it can reach (`@command.ok`, `diagnostics`, `testFailed`,
   `invalidInput`, `operationalFailure`, `unavailable`, `trap`,
   `programFailed`), the denied, stale, malformed, busy, interrupted-write,
   and exhausted paths included, and validates every envelope; the exhausted
   envelope of every command is reached through the output hook; a result
   a command cannot reach is listed with the sentence that makes it so;
   the read-only comparison of step 19 is run over every preview that
   exists at the exit. The test runs on the three platforms of the
   workflow.
3. Close each gap with a case written by hand from the chapters, in
   `conformance/rules.tsv`.
4. `exit.md`: the clause table, both suites' commands and counts per
   platform, the identity and evidence rows with their results, coverage
   14 item by item, the platform assumptions the publisher rests on in the
   architecture's three-part form, one column per platform, with the
   differences the platform table records (Q54) and the three exchanges
   the by-name calls `renameat` and `unlinkat` cannot detect stated apart
   from the chapter 03 contract, the limits the plan states (a process that
   dies between two moves leaves a mixed tree, with the pin's sentence; a
   written document whose directory flush failed is not durable and is not
   flushed again; a process killed after its last move and before its
   output is read; a
   helper in one of the project's own targets is not protected by an
   approval; another program between two moves; the coordination lock holds
   among commands that lock the same object; a module that spells a
   registered code is reached by position), the coordination file as the
   one artifact the tool leaves in a package, what stays unavailable
   (`project *`, `build`, `mcp`, the slow checks, no time limit, the forms
   the questions left open), the questions' state. Green checks are
   recorded as evidence of call order and refusals, not of crash
   durability. The README's status and the release roadmap's M3 row are
   updated on the integration branch.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `m3_owner_forms_have_cases` | positive | the owner table | every M3 row's identities resolve, with an accepted and, where a diagnostic is named, a rejected case | execution model, "Definition of done" |
| `m3_owner_gap_detected` | negative | the table with one invented identity | exactly that identity reported | the same |
| `m3_diagnostics_have_cases` | positive | the codes the table gives to M3 | each expected by a case, or host-only with its sentence | 07 Required coverage 2 |
| `m3_evidence_rows_have_cases` | positive | rows I1 to I32 | each `V2-` identity an active case, each `ATK-` a host test | architecture, section 2 |
| `m3_coverage_14` | positive | the items of required coverage 14 | each has a case or host test; "edits across files written document by document" and "an interrupted write reported with each document's `written`" are answered by the write-path rows of step 19 | 07 Required coverage 14 |
| `m3_no_unavailable_m3_form` | positive | every case expecting `@tool.unavailable` | none is an M3 form | 07: "Unavailable is not invalid" |
| `ATK-schema-every-ending` | positive | every command through every reachable result, the exhausted envelope, the busy package, a move that failed after another succeeded, a flush that failed after a move, and a syntax rejection included, on each platform; every row of the outcome matrix of Q50, for `edit`, `fmt`, `lint`, and `approve` alike | every envelope validates and each outcome gives the result, exit, status, `written`, and `durable` the matrix names; the unreachable pairs are listed with their sentence | 05: "A producer MUST validate every document it emits"; release gate: "including denied, stale, malformed, and exhausted paths"; Q50 |
| read-only at the exit | positive | every preview command of the surface over the tree of step 19's row | the tree is byte-for-byte equal, directory listing included | Q17 |
| both suites | positive | the corpus runner and the test command of this step | 0 failed, 0 unknown, 0 unavailable required, on each platform | execution model, "Milestone completion" |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-resolve -p vibra-types -p vibra-interp -p vibra-fs-scope -p vibra-host -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0 on Windows, and in the pull request's Linux and macOS
checks; the counts are pasted into `exit.md` per platform.

## Stays unavailable

Listed in `exit.md`: `project *`, `build`, `mcp`.

## Excluded

Merging to `main`, which is Hannah's.

## Completion evidence

- [ ] `exit.md` has every clause met with its evidence, or the milestone
      is not exited and the record says which clause.
- [ ] The six audit tests and `ATK-schema-every-ending` pass on the three
      platforms.
- [ ] `conformance/rules.tsv` has one `active` row per case the
      audit required.
- [ ] The validation commands exit 0.
