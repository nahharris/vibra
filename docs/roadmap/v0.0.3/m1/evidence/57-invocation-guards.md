# Step 57 evidence for invocation guards

[Guide 57](../steps/57.md) covers the guards of each invocation of a plan in
X3-29. The integration base is `b22af74d`.

## What was already built, and what this step adds

Steps 52 and 55 built the guard edges of a procedure's body and stored
plans. A plan's guards are lowered into the callee's body (`lower/emit.rs`
`guard` and `return_value`), so `Inst::Plan` evaluates none of them, and
each `await` starts a new invocation through `nexus/context.rs`
`start_await`, which allocates a fresh frame for the arguments and the
guard state. Step 57 found each item of its guide in that lowering and
adds no compiler change. It adds the evidence the guide asks for: host
tests, a differential test with host submissions, and one fixture.

The expectations below follow from
[callable contract execution](../../../../spec/06-runtime.md#callable-contract-execution),
[cold plans and invocation identity](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity),
[cold plans](../../../../spec/03-effects.md#cold-plans-and-performed-rows) and
[guards with `else`](../../../../spec/02-type-system.md#guards-with-else).
They were written before any executor ran the programs.

## Host tests

- `vibra-lower` `invocation_guards::a_saved_plan_refused_twice_is_two_invocations_and_no_body`:
  a plan whose `requires … else` fails, copied and awaited through both
  names, is invocations 2 and 3. Each enters the predicate and the
  consequence once. Neither enters the body (its `probe`, its nested
  `await`) nor the `ensures`, which would replace the consequence. A
  passing await after them is invocation 4, so the refused ones are taken
  and not missing. Each call of a consequence keeps the origin of the
  declaration. The run leaves no live storage, at both quotas.
- `invocation_guards::a_saved_plan_that_passes_twice_runs_its_body_and_exit_guard_once_each`:
  a passing plan awaited twice is invocations 2 and 4. Each body awaits
  `step` (3 under 2, 5 under 4), resumes in its own invocation without
  asking the entry guard again, and replaces its own candidate once.
- `invocation_guards::building_and_copying_a_guarded_plan_runs_no_precondition`:
  building, copying, listing and storing a refused and a passing plan
  enters only `sample`. Awaiting the stored plan alone gives it ordinal 2.
- `vibra-conformance` `differential::submission::each_await_of_a_guarded_plan_answers_its_guards`:
  `V2-RUNTIME-slice-reads-twice` with its `main` replaced and an
  `ensures … else 9` added to `readOnce`, run on the interpreter, the
  stepper and the harness executable at both quotas. Each run's
  dispatches are its own trace's host events, and its document is the
  interpreter's.
  - Refused twice: two awaits of a refused plan (3 and 4) give 7 each with
    no dispatch. The passing await after them is 5, and its read is the one
    dispatch, 6 under 5.
  - Passing twice: an inline refused await (3), then the passing plan
    awaited twice: reads 5 under 4 and 7 under 6, each candidate replaced
    by 9.
  - Every read event names the origin of the `await` in `readOnce`.

The existing `plans::a_guard_runs_at_each_await` and
`plans::an_entry_that_is_a_procedure` stay as they were.

## Fixture

`V2-RUNTIME-guarded-plan-awaited-repeatedly` is a `workspaceTest` with one
guarded `proc step` (`requires positive(n) else 0i32`, `ensures
positive(r) else 9i32`, body `n - 2`). Its predicate calls
`Ordered.compare` at `I32` directly, so the fixture does not need step 76.
The test awaits each of three plans twice: the refused one gives 0 twice
(an `ensures` on the consequence would give 9), the passing one 3 twice,
and the replaced one 9 twice. The trace is empty. The revision
`sha256:ec98e345…baaeb` was computed by `conformance/tools/revisions.ps1
-Tree` from the framing of
[chapter 05](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity).
The same calculation reproduces the recorded revision of
`V2-RUNTIME-requires-else-on-await`, the control.

## The cells of the guide

Measured on the merged head (with step 76), on the interpreter, the
stepper and Windows at both quotas, every case marked `matched` in a
focused copy of the corpus:

| Case | Before (`b22af74d`) | After | Why |
| --- | --- | --- | --- |
| `V2-RUNTIME-plan-awaited-twice` | matched | matched | |
| `V2-RUNTIME-slice-guard-refuses` | matched | matched | |
| `V2-RUNTIME-slice-exit-guard-replaces` | matched | matched | |
| `V2-RUNTIME-requires-else-on-await` | pending | matched by step 76 | agrees here |
| `V2-RUNTIME-ensures-else-on-await` | pending | matched by step 76 | agrees here |
| `V2-RUNTIME-invocation-gaps` | pending | pending | `assert.equal of another type Result(Str FsError)`, step 45 |
| `V2-RUNTIME-guarded-plan-awaited-repeatedly` | new | matched | |

On `b22af74d` the two `Ordered` cases were refused as `non-static
contract call`: the inherited default body of `Ordered.greater` calls
`Ordered.compare` at its open `Self`, as step 52 found. The guide lists
blockers 53 and 55 only, and step 76 lifts this one. Before the merge, a
scratch copy with `Ordered.greater(n 0i32)` and `Ordered.greaterOrEqual(r
0i32)` replaced by user `gt` and `ge` over the static `Ordered.compare` at
`I32` (expected revisions set to the edited trees') matched on all three
executors. Step 76 landed meanwhile and moved both cells. Both cells
agree on the merged head too.

`V2-RUNTIME-invocation-gaps` is refused before anything runs, by the
`assert.equal` over `Result(Str FsError)` that step 45 owns. Trace gaps
alone cannot prove guard execution, so the ordinal gap is shown by the
host tests above: refused invocations take ordinals that a later event
counts.
## Verification

The tested head is `4eb8674a`: step 57 merged with `origin/v0.0.3/m1` at
`80bbb519` (step 76), then formatted. The block of the
[handoff](../../handoff.md#verification-and-handback) ran on the merged
head through `affected.ps1` (12 of 22 crates: vibra-build, vibra-cli,
vibra-codegen, vibra-conformance, vibra-fmt, vibra-host, vibra-interp,
vibra-lower, vibra-nexus-bridge, vibra-nexus-eval, vibra-types,
vibra-workspace, and the corpus), with locked offline dependencies, both
archives built first, on `x86_64-pc-windows-msvc` with rustc 1.96.1.
Archive SHA-256: system
`4F079173E0B228F7B249A98C300EC05BF104F606604238330EAD9E7CA6F6B36E`, harness
`BA211E6EB9F65C84FDC36DA358EEBF86E59A6BD139060D0E039FCCC6900E607A`.

| Gate | Exit | Count |
| --- | --- | --- |
| system and harness archives | 0, 0 | |
| tests of the affected crates, all targets | 0 | 3113 passed, 0 failed, 5 ignored |
| corpus runner | 0 | 1882 passed, 0 failed, 0 unknown, 0 unavailable |
| clippy, Linux clippy, doc | 0 each | |
| `cargo fmt --all --check` | 1, then 0 | see below |
| boundary selection | 0 | 46 passed |
| `invocation_guards` and `each_await_of_a_guarded_plan` after formatting | 0, 0 | 3 and 1 passed |
| `revisions.ps1 -Check`, `check-table.ps1`, `git diff --check origin/v0.0.3/m1` | 0 each | |

The corpus runner matched 481 cases on the interpreter, and 337 on the
stepper and on Windows, each at a quota of one and unbounded, with 0
pending, 144 unavailable and 0 failed. Linux was linted only; macOS was not
run.

In the affected run, `cargo fmt --check` asked to wrap three statements
of the new tests and nothing else. `4eb8674a` formats them. The two new
selections passed again on it, and so did `fmt --check`, the boundary
selection, Linux clippy and doc. Before the merge, the coverage selection
passed 32 tests on `8cf70682`. Logs are in [57-logs.zip](57-logs.zip).
