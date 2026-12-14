# M4 gate 3: review of the comparison

The review of step [34](../steps/34-review-breadth.md): steps 30 to 33 as
merged, before the agreement is registered.

| Reviewer | Model | Scope | Commit read |
| --- | --- | --- | --- |
| A | Astra 6.3 | the comparison, the dispatch lists: I13, I19, I21, I31 | `5637a0c4` |
| B | Opus 5.5 | the expectations, the two inventories, the platforms: I20, I28, I29 | `5637a0c4` |

**Independence.** Opus built steps 30 to 33. A is another model. B read them
in a session that had not written them, but with the model that had, so the
inventories have the weaker review. The integrator (Opus 5.5, orchestrating)
ruled each finding, and wrote two small parts of what was read: the process
scan of `ambient_reads.rs` and the jobs of `ci.yml` at step 31.

B derived the nine expectations of the slice from the chapters, the programs
and the worlds before opening them. All nine equal the recorded documents,
but for the `message` of one failure, which chapter 06 leaves out of the
contract. No finding shows a wrong result of an executor. The findings are of
the tests: what they would let pass. None of the 18 cases that match today
matches for one of the reasons found.

## The questions of the step

| Question | Answer | Evidence |
| --- | --- | --- |
| Can the three executors agree while all are wrong? | Yes, on every field only shared code decides: drivers, redaction, policies, startup, grant projections, limits, the results of events, the bytes of streams. The hand-derived expectation holds those | B, question 1 |
| Is each expectation what the chapters require? | Yes, for the nine of the slice, derived whole. The other nine were read against the chapters, and their computed fields recomputed | B, questions 1 and 2 |
| Does the comparison compare result, exit code and trace? | Yes, when the case has a document | A, Q1; A-01 |
| Is anything excused from it? | The `message` of a startup failure, as chapter 07 says. Diagnostics are not compared on native code | A, Q1; B-10 |
| Can a `matched` cell be true by accident? | Yes: without a document, without a run, or after a first failure that is dropped | A-01, A-02, A-03 |
| Does `Watched` see every dispatch, and can a request go around it? | It sees every one; no other route was found | A, Q3 |
| Is a gap missing from the inventory? | No construct of the five drawn is hidden. Three rows claim more than a program can do | B, questions 3 and 4; B-04 |
| Does a row run on Windows only without saying so? | No; two weaknesses of how it is said | B-08, B-12 |

## The five constructs

B drew them from the 155 headings of chapters 01 to 06 with a seeded
generator.

| Construct | In the inventory |
| --- | --- |
| Scope policies (03) | `grant.restrict`, gap |
| Cold plans (06) | `procedure call` and `Expr::Await`, supported; a stored plan under `Construction::Record`, gap |
| `return`, `try`, `await` (01) | `Expr::Return` and `Expr::Await`, supported; `Expr::Try`, gap |
| Bounds (02) | `non-static contract call`, gap |
| Tail calls (06) | the six `tailCall` rows |

## The invariants

| Invariant | Reviewer | Input | Outcome |
| --- | --- | --- | --- |
| I13 | A | a read the policy refuses, on all five runs, the linked executable included | holds: one dispatch on each and no event |
| I19 | A | one changed field at a time: driver version, standard error, result, code, stream kind, format | holds: each is reported by its path or refused by the schema. Without an expected document nothing is compared: A-01 |
| I20 | B | the nine documents derived by hand; the spans, revisions and seeds of the other nine | holds |
| I21 | A | both native runs forced to the unbounded quota | the observation is the same; the test does not notice that the quota was not applied: A-04 |
| I28 | B | the stepper asked in place of native code; each host operation as a program; the walk of `uses` cut short | broken on Linux: B-01; B-04, B-06 |
| I29 | B | the archive hidden; a scan of every test for `cfg`; the logs of Linux and macOS | holds, with one condition of a test's own: B-08 |
| I31 | A | a file of 70,000 bytes under 65,536, then the same output with another status | holds on all five runs |

## Rulings

`fix`: fixed in step [35](../steps/35-fix-breadth.md), with a test that fails
before the fix. `tabled`: not fixed at this gate, with the owner.

| Finding | Severity | What | Ruling |
| --- | --- | --- | --- |
| A-01 | blocker | without `expect.targetRun` a changed trace, or no document at all, passes | fix: the stepper and native code are compared as a document or fail |
| A-02 | blocker | a case whose check fails counts as a match of the stepper and of native code, with no run | fix: a row of a case that is not executable fails, and an ending before any run is no match |
| A-03 | blocker | the question whether an executor is missing runs the first case and drops a failure of it | fix: the capability is asked, and each case and quota is run once and judged |
| A-04 | major | both native runs can be unbounded and nothing notices | fix: a process is held to its quota by the yields it counts |
| B-01 | blocker | two tests of the gap inventory fail on Linux, where a refused form is read as an operation that is not run | fix: one answer on every platform, and a test of the other platforms' path on every host |
| B-02 | major | no job on macOS runs the tests of `vibra-conformance` before `main` | fix: a job of every pull request |
| B-03 | major | nothing holds the stepper's scalar operations to their names; `HOMES` names a test of something else | fix: the old test returns |
| B-04 | major | three host operations are `supported` and take a `U64`, which no program of the slice can make | fix: `gap`, and the truth of the row is asked of what a program can do |
| B-05 | minor | no matched case notices a wrong error case handed to the program | fix: one more case of the corpus. The slice stays nine |
| B-06 | minor | no test fails when the walk of `uses` stops at a refused intrinsic | fix, with the case B names |
| B-07 | minor | `tailCallReturnAwait` is supported on the stepper's evidence alone | fix: a linked program with 100,000 transfers |
| B-08 | minor | a test decides its platform by a condition of its own, and its comment is false | fix, and the scan reads the two test directories it left out |
| B-09 | minor | four more successors in `HOMES` assert less than the old tests | fix: they assert the same |
| B-10 | minor | only a comment in the source says that diagnostics are not compared on native code | fix: the runner says it, and so does the registration |
| B-11 | minor | an archive older than its source gives green tests | fixed by step 36: the registered commands build both archives first, in a clean checkout. A check of the archive's age is tabled: v0.0.3-m3, where `vibra build` finds its archive |
| B-12 | minor | `pendingCleanup`: item 13 of chapter 07 says cleanup and no chapter defines it | tabled: Hannah, since it is a sentence of the specification. The row stays a gap |
| B-12 | minor | `NOT RUN` without the test's name; a test that would pass silently once Linux has a native target; stale lines of `ci.yml` in two guides | fix |
| A, Q5 | note | a native process that never ends stops the run | tabled: v0.0.3-m1. A hang prints no line and passes nothing, the jobs of CI have a limit, and no bound of the registration may measure the machine |

What the reviewers left unchecked: no reviewer ran anything on Linux or macOS;
B did not repeat the mutations of step 32, whose controls A read and ran in
part; and no test holds a `Str` at an early `return` on native code.

The reviews follow as the reviewers wrote them, with their headings one level
down.

## Reviewer A
GPT-6.3-astra (high) · reviewer A · 5637a0c4f5af129fbd6f91c4dc241d7305872cb5

### Commands and exits
- git rev-parse HEAD and git status --short --branch both exited 0, detached and clean.
- cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system --quiet (0), then cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness --quiet (0).

- cargo test --locked --offline -p vibra-conformance --test it --all-features --no-run --quiet (0).
- cargo test --locked --offline -p vibra-conformance --test it --all-features --quiet -- review_a --nocapture --test-threads=1 (0, four temporary probes in differential/submission.rs passed, 207 filtered out). TMP and TEMP pointed to this worktree's target. The two one-case runner invocations both returned 0. No whole suite.
- git log -5 --oneline and git diff b8a956ee..HEAD -- crates/vibra-conformance/tests/it/differential.rs (0). PowerShell reads included a failed case.vibon lookup, corrected to case.toml.
- Restored the temporary test with git checkout -- crates/vibra-conformance/tests/it/differential/submission.rs (0) and refreshed LastWriteTime. git diff --check (0) and git status --short --branch (0, clean detached HEAD).

### Invariants
|Invariant|Input|Outcome|
|---|---|---|
|I19|Changed driver version, stderr, result, code, stream kind and format on reads-twice|First four reported their precise paths. Last two failed schema validation. Removing expect.targetRun bypassed the entire comparison (A-01).|
|I13|Changed a.txt to a.bin in a copy of the checked reads-twice case, including a real Windows link|All five runs recorded only (FsReadText, 4), with no entry event. Interpreter room 268432939, other four 268434320. No bypass.|
|I21|Forced unbounded for both requested native quotas on reads-twice. Also replayed a document and tested a check failure.|Matched at 0/0 yields versus 0/28 for correct invocations. Replaying the document passed. A stale row matched with zero runs.|
|I31|70,000-byte file under 65,536 bytes, then same output with statuses 1002 and 1004|All five produced the expected exhaustion document, only read 4 and no entry event. Rooms 63019 and 64400. Both native statuses 1002. Replaying as 1004 removed the host event. Neither status matched the ordinary case.|

### Findings

#### A-01 · blocker · An omitted expectation disables the comparison
crates/vibra-conformance/src/differential.rs:991–1018,1382–1387 and tests/it/differential.rs:2338–2344. Chapter 07:1139–42 says “For a `workspaceRun` case the compared observation is the `@targetRun.v2` document, and executors agree when the documents are equal as decoded values, the `message` of a `failure` aside.” Copy slice-reads-twice into a one-case corpus with matched cells, remove the targetRun key and its file, and run vibra-conformance --root <cases>. All three lines said 1 matched, 0 failed, exit 0. On that loaded case compare_observation returned Ok(None) both for a changed trace driver version and for document=None. With the key present the change was reported at auditTrace.drivers[0].version. Require expect.targetRun for executable workspaceRun comparisons and reject absent actual documents. Add the negative case to the runner and gate. Other slice tests explicitly unwrap this key, but slice_agrees itself does not.

#### A-02 · blocker · A static failure counts as a successful executable run
crates/vibra-conformance/src/differential.rs:504–507,608–610,723–726,1259–1284 and src/bin/conformance.rs:35–46. Chapter 07:1132–33 says “An executable case is an `interpret`, `workspaceRun`, or `workspaceTest` case whose program the check accepts, however its run ends.” Copy V2-RUNTIME-run-static-error alone with matched stepper and Windows cells. The runner exited 0, interpreter 0 matched, stepper and native each 1 matched. Native judge returned Matched with builds=0, runs=0. The inventory loop uses all discovered cases, bypassing the already computed executable membership. A separate inventory completeness test can detect a stale row. Reject non-executable rows in the runner and make pre-execution endings ineligible for differential success. Retain interpreter static-error comparisons for ordinary corpus coverage.

#### A-03 · blocker · A first failed native execution can be discarded
crates/vibra-conformance/src/differential.rs:1234–1247,1274–1276. Chapter 07:1155–56 says “A listed match that fails, fails the gate.” The availability probe actually invokes the first executable case and keeps only Missing. In a single matched reads-twice corpus, return HandlerError on just the first native call to executor_reports_with, then use the real observer. Three native calls, 1 matched, 0 failed, no failures. The production observer can launch an extra unbounded run when that first case lowers. The failure injection was at the observer seam. No such transient failure was observed on the current full corpus. Use the capability check without running a case, or consume that first result exactly once in judge. Test the failure and call count. This path belongs to the runner, outside slice_agrees.

#### A-04 · major · The quota label can disagree with the run
crates/vibra-conformance/src/differential.rs:776–777,826–836 and tests/it/differential.rs:2329–2373. Chapter 07:1146–47 says “Every stepper and native case runs with an unbounded scheduler quota and with a quota of one.” Feed judge the real native observer for reads-twice with its quota argument forced to Unbounded. Both processes reported zero yields and the case was Matched. The actual one-step control yielded 28 times. The gate uses the same comparison and counts labels. The independent process helper in submission.rs:206–229 checks yields for its own invocations, so it cannot catch a wrong argument in run_native. Current production argument mapping is correct. Assert the requested argument at the production process boundary and check the existing yield evidence on a known multi-checkpoint case through that same path. Keep counters outside cross-executor document equality.

### Q2. Process and program identity
A-01 through A-04 describe the false passes and their limits. Empty stdout failed and a syntactically closed 216-byte output lacking auditTrace failed schema validation. A stand-in returning the complete 4403-byte reads-twice output and status 0, ignoring the world and arguments, was Matched. The existing a_malformed_output_is_a_failure positive control also accepts such a stand-in. Equality alone cannot authenticate an executable. In the unmodified gate each build is selected by case directory, under a unique serial and case id (differential.rs:697–705,729–742). No accidental cross-case selection observed. A process with no output differs from the pre-launch success path in A-02. The existing one_build_per_case counts separate runs, not the processes behind the printed lines.

### Q1. What equality checks
Chapter 07 lines 1137–43 require equality “as decoded values, the `message` of a `failure` aside.” Chapter 06 line 1510 says “`message` is text for a person, not part of the contract”. In runner.rs:457–466 and observation.rs:21–27 only auditTrace.events[i].failure.message of a startup event is cleared. The startup list's failure atom stays. Format atoms and stream kind @bytes are schema constraints, so changing them fails decoding. Layout, field order and literal spellings reduce to typed values. launch.rs:338–387, 460–605 and observation.rs:34–69 retain result, optional applicationCode, stdout and stderr bytes, ordered startup (binding, status, failure), trap (trapCode and optional sourceId/start/end), and the decoded auditTrace including header and event order. No permission to drop a whole document. The separate status check is differential.rs:852–892.

### Q3. Dispatch boundary
The submission test wraps the interpreter at submission.rs:140–149, the stepper at differential.rs:586–591 and the linked entry at harness.rs:135–143. launch.rs:750–780 supplies only Recording to the entry and appends the request before delegating, including refusals. The forwarded commit, narrow and test_world methods are not HostRequest dispatches. No alternate HostRequest route in scope. The ordinary interpreter comparison at differential.rs:442–447 does not collect a list. The submission test makes its own watched run. Startup is outside the entry by Q12. The system executable has no list.

### Q4. Status ambiguity
Read all 18 matched Windows targetRun fields via PowerShell. All have a snapshot. Sixteen return an application code, including 255. The only operational failures, run-required-refused and slice-required-refused, have startup.failure and demand 1003. None admits 1002 or 1004. In the ambiguous branch 1002 adds RuntimeMemoryExhausted, 1004 does not. compare_observation checks hostEvent independently at differential.rs:978–983. Step 32 also checks status 1002 explicitly at submission.rs:974 and 978. A claim that the *whole* documents of exhaustion and plan refusal are always identical is too strong. A startup trace or dispatch on a run that reached the entry is evidence unavailable to a pre-start refusal.

### Q5. Process lifetime
The registration needs the explicit fresh build specified by architecture section 4. The previously reported archive issue is outside this report. At differential.rs:776–793 the input thread prevents a full-pipe deadlock during normal exchange, but wait_with_output has no deadline. A child stuck before exit can stall the run indefinitely, including at quota one (06:1882–83). No successful line would be printed for that invocation. Use an external deadline that fails the run and terminates the process tree, retaining case and quota. I did not start an indefinitely hung process.

### Other notes and assertion audit
- 30 confirmed. judge takes no inventory. summarize_executor interprets its result against a cell. Fresh drivers are constructed at differential.rs:510 and harness.rs:251. The read-only fixture would not distinguish reuse of an unchanged driver. The edited-program loop elsewhere is outside the assigned files.
- 31 confirmed environment inheritance. Command sets pipes and quota without env_clear. harness.rs:173–225 and 242–263 read arguments and stdin for controls and world. No alternate input found there. The external process-scan test is outside scope. One Command::new in the production arm agrees with the stated exception.
- 32 confirmed the observation alone has no dispatch count. The resumed-call controls at submission.rs:699–727 explicitly require an unchanged document and reject ordinal 6 twice, even with a refused second call. The exact invocation limit alone cannot detect a duplicate after the last successful read if the reply is ignored. The pending probe at 351–364 checks the precise narrow fault text and panics on unexpected answers. The checked-in policy-refusal row at 734–759 runs in process only.
- Reviewed git diff b8a956ee..HEAD for tests/it/differential.rs. atk_parity_inventory_complete, atk_differential_no_regeneration, a_missing_executor_is_reported and the_runner_executor_lines_follow_executor_all replace pending/missing assumptions with platform and count assertions, as reported. The absent-diagnostics mutation still clears a present list. No lost assertion identified in those edits. The stand-in positive control uses a stepper document as simulated process output, while the case expectation remains independent.

## Reviewer B

Model: Claude Opus 5.5 (`claude-opus-5-5`).
Commit read: `5637a0c4f5af129fbd6f91c4dc241d7305872cb5` (detached, worktree `m4-34-b`).
`git status` is clean at the end. Every edit and probe named here was undone.

### Findings, most severe first

#### B-01, blocker: two gap-inventory tests are red on Linux at the gate commit

- Where: `crates/vibra-conformance/tests/it/coverage/gaps.rs:575-590` (`runs`),
  with `executable_operations` at `:407-419`; the asserts at `:734` and `:792`.
- Breaks: step 33, "Read: all exit 0. Platforms: the three, every row." and I28,
  "Each inventory is exactly the code's enumeration".
- Seen: CI run 49385614845, job `test vibra-conformance (ubuntu-latest)`, is a
  **failure** at this commit: 204 passed, 2 failed, 1 ignored.
  `atk_native_gaps_complete_and_true` and
  `a_form_is_supported_exactly_when_the_slice_has_it`, each with
  `Untrue(Operation, "workspaceRun", Windows)`.
- Cause, reproduced on Windows by making `runs` ask the stepper as it does
  elsewhere: the same two tests fail with the same values. `runs` is given the
  **first** case of each operation, which for `workspaceRun` is
  `V2-GRANT-env-name-denied`. The stepper answers `Unavailable("not lowered:
  Expr::Match")`, and `runs` reads any `Unavailable` as "does not run the
  operation". The comment "asks the stepper, which refuses the same operations"
  leaves out that the stepper also refuses forms.
- On Windows the answer is right for a weak reason: the executor stops at
  `@tool.missingLinkTool` before it lowers, and any error counts as "runs".
- macOS takes the same path, so it fails too (inferred; no CI job runs this
  suite there, see B-02).
- Fix: ask with a case known to lower (`RUN_CASE` for `workspaceRun`), or ask
  about the operation alone, not about any refusal.

#### B-02, major: no CI run gives the macOS output step 37 needs

- Where: `.github/workflows/ci.yml:140` (the matrix of `test-suite`).
- Breaks: step 37, "On Linux and on macOS: the same, from the CI runs of the
  freeze commit" and "A command that could not run is a failure, not an
  omission."
- `cargo test -p vibra-conformance` holds `slice_agrees`, the submission rows
  and the inventory tests. On a pull request it runs on ubuntu and windows only.
  macOS gets it only on a push to `main`, after the merge.
- macOS jobs also may get no runner: they were cancelled for `7c29c09a`,
  `e456045f` and `48aec4f3` ("The job was not acquired by Runner of type
  hosted"). At the gate commit the macOS `lint`, `test` and corpus jobs did run
  and pass.
- Fix: add `macos-latest` with `vibra-conformance` to the `include` list, and
  say in step 36 what a macOS job without a runner means for the registration.

#### B-03, major: the stepper's scalar mapping has no test, and `HOMES` says it has

- Where: `gaps.rs:291-292`; the code is `crates/vibra-nexus-eval/src/lib.rs:154`
  (`runtime_op`).
- Breaks: `gaps.rs:163-164`, "with the tests that assert the same of the current
  code. Every other test of the list is a row."
- The old `the_runtime_names_each_operation_as_the_execution_ir_does` held each
  of the 76 **scalar** operations to its name after `runtime_op`. Its successor
  in `HOMES`, `an_operation_number_is_the_position_of_the_operation_the_verifier_admits`,
  is about the list of **host** operations.
- Mutation: `ExecInt::Sub => IntOp::Mul` and `ExecInt::ShiftRight =>
  IntOp::ShiftLeft`. **Every test stays green** in `vibra-nexus-eval`,
  `vibra-nexus-bridge`, `vibra-codegen`, `vibra-lower`, `vibra-nexus`,
  `vibra-build` and `vibra-conformance --test it` (206 passed).
- The slice has no arithmetic, so nothing is wrong today. v0.0.3 M1 slice 1
  builds on this mapping, with the stepper as the judge of lowering.
- Fix: bring the old test back in `vibra-nexus-eval` (the loop over
  `ScalarOp::all()` is five lines) and name it in `HOMES`.

#### B-04, major: three `hostOperation` rows are `supported`, and no native program can perform them

- Where: `conformance/native-gaps.tsv:358`, `:359`, `:374`: `io.stdinText`,
  `io.stdinBytes`, `random.generateBytes`.
- Breaks: the file's own header (`:20-21`), "An interface or provider row says
  the launcher binds a grant leaf of it. What the grant can perform is the
  hostOperation row's to say."
- Each takes a `U64`. A `U64` literal is the refused form `other literal`, and
  the only supported intrinsics are `fs.validNames` and `u8.equal`, so no
  program of the slice has a `U64` to pass.
- Smallest input: `await StdinText.read(input 10u64)` in an entry with a
  `StdinText` leaf. Interpreter: `@command.ok`. Stepper and native:
  `not lowered: other literal`. The same for `StdinBytes.read` and
  `RandomBytes.generate`.
- The other eleven are true: nine I ran in one linked program against the
  interpreter at both quotas, `fs.readText` and `env.readArgs` the slice runs.
- The cells meet step 33's test ("covered by the runtime's reader"), so the
  fault is in what the file tells its reader.
- Fix: mark the three `gap`, owned by v0.0.3-m1, and test the row with the
  argument types; or say in the header that the row speaks of the runtime's
  reader and not of a program.

#### B-05, minor: the 18 cases do not see which error case the program received

- Where: the slice corpus; code at `crates/vibra-codegen/src/function.rs:178`
  (`shape_words`) and `crates/vibra-lower/src/layout.rs:204` (`host`).
- 07 "Differential execution": "The comparison covers canonical values, exit
  codes, typed errors". The typed error in the document is written by the
  broker. What the program got shows only if the program looks, and none does.
- Mutation: the case indices reversed in the code generator. All 206 tests of
  `vibra-conformance` pass, all 18 native cases included. One unit test sees it
  (`vibra-codegen`, `a_host_transfer_is_one_call...`). The same mutation in the
  lowering is seen by three tests, none of them a case of the corpus.
- A program that does see it lowers today: `let Result.err(error:
  FsError.notFound()) be await DirReadText.read(notes at) else return
  ExitCode(3u8) endlet return ExitCode(0u8)`, on an absent file. The three
  executors agree on it at `5637a0c4`, and it fails under the mutation.
- Fix: add that program as a tenth slice case, before the freeze.

#### B-06, minor: a question with an answer in the corpus. No test fails when `uses` stops at a refused intrinsic

- Where: `crates/vibra-lower/src/lib.rs:343`; `gaps.rs:1262`.
- Breaks: `lib.rs:340-341`, "stops at the first refusal, which hides what comes
  after it; this goes to the end."
- Mutation: `break` after `OTHER_INTRINSIC`. `vibra-lower` and the 21
  `coverage::` tests pass. The test's case, `V2-RUNTIME-run-stdin`, meets its
  one refused intrinsic last.
- The inputs that would fail: **`V2-GRANT-release-optional-absent`** and
  `V2-RUNTIME-run-stale-approval-reported`. They are the only two of the 27
  `workspaceRun` cases whose answer changes; the stopped walk hides six forms
  and 24 rows, `str.concat` and `u64.add` among them.
- Fix: mark the first `matched` in `parity_agrees_with_the_gaps` and expect a
  conflict on `str.concat`.

#### B-07, minor: `return await` through 100,000 transfers has no native evidence, and could have

- Where: `gaps.rs:69-76`; `native-gaps.tsv:414` (`tailCallReturnAwait`,
  `supported`).
- `ITEM_13` says it names "the tests that meet it on Windows". Both tests named
  run on the stepper. The only native tail awaits are the two of
  `slice-tail-await`.
- The note of step 33 that no linked program performs 100,000 is true of the
  tests and not of what can be written: a `proc` that reads, then `return await
  spin(notes at)`, under `limits: {invocations: 100000u64}`, ends by itself when
  the limit refuses the read. I linked and ran it: 100,001 tail transfers, 2 peak
  frames, peak live 816 bytes, live 0, at both quotas, with equal documents. The
  peak is 816 at 1,000, 2,000 and 4,000 too.
- So the cell is **true**; its evidence is missing. With the harness the
  document is 118 MB and a run takes 70 s, so a test should use the `system`
  profile or compare the counters at 1,000 and 10,000.

#### B-08, minor: a test decides its platform by a condition of its own

- Where: `gaps.rs:568`, `(admitted || cfg!(windows)).then_some(admitted)`.
- Breaks: architecture section 4, "The capability is one function of
  `vibra-build`, and no test decides a platform by a condition of its own." (I29)
- Its comment (`:563-564`), "The driver of directories is for Windows alone", is
  false: `crates/vibra-host/src/system/fs.rs` says it is supported on Windows,
  Linux and macOS, and `vibra_fs_scope`'s `supported()` is `true` on POSIX.
- The scan that would see it, `every_platform_decision_of_a_test_reads_the_capability`
  (`architecture_boundary.rs:1615`), reads four test directories, and neither
  `vibra-conformance/tests` nor `vibra-build/tests` is one.
- Fix: use `native_target().is_ok()`, correct the comment, and add the two
  directories to the scan with the exceptions it needs (`command.rs:100,123`
  test the capability itself and a file name).

#### B-09, minor: four more `HOMES` successors assert less than the old test

- `only_workspace_run_and_workspace_test_take_a_host_world` (`gaps.rs:364`): the
  old test refused a world on `interpret` and `workspaceCheck`; the new one
  tries `reader` alone. Mutation: both operations allowed a world in
  `manifest.rs:618`. All 206 tests pass.
- `a_malformed_world_is_reported_once_per_diagnostic_at_the_document` (`:372`):
  the old test counted three diagnostics, none twice, each at `world.vibon`. The
  new one looks for `handler failed` in the output.
- `a_malformed_world_fails_its_case_and_not_the_corpus` (`:376`): the old corpus
  had four cases and the three others passed. The new one has one case, so "and
  not the corpus" is not asserted.
- The two natives homes name `vibra-native`'s vectors only. The interpreter has
  its own implementation now, which 06 "Native implementations" allows when both
  are "held to the same independent vectors". The interpreter's half of that
  should be named too.
- Fix: strengthen the successors, or make the tests `suite` rows.

#### B-10, minor: what is not compared on native is said where no reader of the result looks

- Where: `crates/vibra-conformance/src/differential.rs:145` is the only place.
  `native-parity.tsv` has no notes, and the runner prints `native: 18 matched`.
- Unchecked for `run-reads-note`, `run-required-refused` and
  `slice-required-refused`: the code, level, source and span of each expected
  diagnostic.
- The chapters ask no more of the comparison (07: "the compared observation is
  the `@targetRun.v2` document"), and the failure's code is in the document.
  06 "Entry outcome" also asks for the diagnostic on standard error;
  `atk_native_exit_status_linked` holds that line's code, not its place.
- Fix: one line in the runner's output or in the registration of step 36.

#### B-11, minor: an archive older than the source gives green tests

- Where: `crates/vibra-build/src/link.rs:71` (`archive`) asks only whether the
  file exists.
- Input: `Ending::StartupFailed) => 1005` in `launcher.rs:76`, archives not
  rebuilt. `vibra-build` (38) and `vibra-conformance` `differential` (34) pass
  against an executable that still exits 1003. CI builds from a clean checkout,
  so this is a danger for local evidence, and step 37's Windows run is local.
- Fix: refuse an archive older than the newest source of the bridge and its
  dependencies, or make the two archive builds part of each registered command.

#### B-12, minor: small faults

- `pendingCleanup` (`native-gaps.tsv`, owner v0.0.3-m1): "cleanup" occurs once in
  the spec, in item 13 itself. No chapter defines it, 06 "Tail calls" does not
  list it, and no milestone of v0.0.3 names it. The row has an owner that does
  not know of it. Item 13 or the row needs a ruling.
- `vibra-build/tests/it/linked.rs:101` prints `NOT RUN: {reason}` without the
  test's name. CI shows 15 equal lines on Linux and on macOS, and which tests
  they are cannot be read. `vibra-conformance` prints the name.
- `vibra-build/tests/it/refusal.rs:199`: off Windows this test prints only when
  `native_target()` fails. Once Linux has a target it passes with nothing run
  and nothing printed.
- The guides of steps 36 and 37 cite `ci.yml:36` and `ci.yml:114`. The lines are
  43 and 217.

### Invariants

| Invariant | Input tried | Outcome |
| --- | --- | --- |
| I20 | The nine slice documents derived by a script of mine from the chapters, the program and the world, before I opened an expectation. The spans, revisions and identity seeds of the other nine | Holds. All nine equal but for one `message`, which 06 "Audit trace" leaves out of the contract |
| I28 | `runs` forced onto the stepper; each `hostOperation` row as a program; all 17 interfaces and providers bound in one linked program; the walk of `uses` cut short | **Broken on Linux (B-01).** Three rows mislead (B-04). Enumerations are read from the code, not copied |
| I29 | The harness archive hidden, then both suites; a scan for `cfg` in all tests; the CI logs of Linux and macOS | Without the archive 8 tests of `vibra-build` and 15 of `vibra-conformance` fail and none passes silently. Off Windows the reasons are printed. **One own condition (B-08)** |

### The eight questions

1. **Can the three agree and all be wrong?** Yes for the fields below, but here
   they are right: my derivation equals all nine. Only shared code decides
   `drivers`, `redaction`, `policies`, `startup`, grant projections, roots,
   limits, invocation 1, event results, stream bytes and the form of the
   document, so agreement shows nothing about them; the hand-written expectation
   does. Each executor itself decides the operation, the grant token, argument
   values, origin, invocation and parent, the number and order of events, and
   the ending. No field was left undecided by a sentence.
2. **The other nine.** Read against the chapters by eye: results, codes,
   ordinals, parents, startup orders and bytes follow. Computed: every origin
   span, the diagnostic spans, the revisions, the seeds of `StdoutText` and
   `IoError`. No fault. These nine were not derived whole before reading, as the
   slice nine were. Diagnostics: B-10.
3. **The gap inventory.** Rows: B-04. `interface` and `provider` rows are true
   as the header defines them. Item 13: the ten `supported` requirements each
   have their named tests and the tests assert the requirement, but
   `tailCallReturnAwait` (B-07) and `pendingEnsuresElse` rest on the stepper,
   and `tailCallDirect`, `moduleValueOnce`, `iterativeRelease` and
   `storageAccounting` on hand-written runtime programs, not generated code. The
   ten `gap` requirements name no test, as they should. `HOMES`: B-03 and B-09;
   for the rest I read both sides of most pairs and found no other loss, with
   the limits given under "Not checked".
4. **Five constructs.** Headings of chapters 01 to 06 (155), drawn with
   `System.Random(34)`; the first five that name an executable construct.

   | Construct | In the inventory |
   | --- | --- |
   | Scope policies (03) | `grant.restrict`, gap, m1 |
   | Cold plans (06) | `procedure call`, `Expr::Await`, supported; a stored plan under `Construction::Record`, gap (header note) |
   | `return`, `try`, `await` (01) | `Expr::Return`, `Expr::Await` supported; `Expr::Try` gap |
   | Bounds (02) | `non-static contract call`, gap. Found only by running a program: no row or note says "a member called through a bound" |
   | Tail calls (06) | the six `tailCall*` rows |

   Beside these: generic functions and generic variant types have no row. They
   do run on native (four programs, equal at both quotas), so nothing is hidden.
5. **Owners.** `build` is m3's item 1; `nonTailRecursion` and `memoryHostEvent`
   are m2's item 4; the output path is m2's item 2; forms, intrinsics, native
   rows, `interpret`, `workspaceTest` and the three clock and metadata
   operations are m1's slices 1 to 12. All agree but `pendingCleanup` (B-12).
6. **Windows-only tests.** Each prints its reason off Windows; see B-08 and B-12
   for the exceptions. `unsupported.rs:49,62` and `command.rs:123` use `cfg` to
   test the capability function itself, which is right.
7. **`conflicts_with` and `uses`.** B-06 gives the two inputs.
8. **CI on a pull request.**

   | Command | Linux | Windows | macOS |
   | --- | --- | --- | --- |
   | `cargo fmt --all --check` | yes | no | no |
   | `cargo clippy ... --workspace` | yes | yes | yes |
   | archive, system | yes | yes | yes |
   | archive, harness | yes | yes | yes |
   | `cargo test -p vibra-build --all-features` (27) | as part of `--workspace` | same | same |
   | `cargo test -p vibra-conformance --all-features` (31, 33) | yes, **red** | yes | **no** |
   | the same with `differential` (32) | within the above | within the above | **no** |
   | the corpus runner (31) | yes | yes | yes |
   | `git diff --check` (33) | no | no | no |

### Verdicts on the gate notes

| Note | Verdict |
| --- | --- |
| 30: `judge` answers without the inventory | Sound. `stale_cells` holds the answer to the cell, and a wrong cell is named both ways |
| 30: the fresh-world row cannot show a shared driver | True as stated. Ordinals and grants are shown to restart; a shared driver is not excluded |
| 31: 1002 and 1004 share a document | Sound. 06 gives the document no field for it, and the status is checked |
| 31: diagnostics not compared on native | Allowed by 07. Say it to the reader: B-10 |
| 31: no time limit on a native process | Accept. `run_native` waits without a limit, so a hang stops the suite and is not a false pass |
| 31: an older archive is used silently | Confirmed: B-11 |
| 31: the process inherits the environment | Accept for the harness, whose world is its input. `atk_native_system_ignores_environment` covers the system profile |
| 31: one `Command::new` in `differential.rs` | Accept |
| 32: double dispatch, pending receipt, refused dispatch in process | `unverified`: I did not repeat these mutations |
| 33: two public functions outside the guide's files | Accept. `uses` needs the test of B-06 |
| 33: one owner per row, the earliest gap | Accept. The header says so |
| 33: the doubtful rows stay m1 | Accept the four `suite` rows; `pendingCleanup` is B-12 |
| 33: `HOMES` is the builder's judgement | One home is false (B-03), four are weaker (B-09) |
| 33: no linked program performs 100,000 transfers | It can, and does: B-07 |

### Existing tests checked for lost assertions

The old tests were read from `f5c3ed69^` against their `HOMES` successors. Lost:
B-03, B-09. In `gaps.rs`, `parity.rs` and the parts of `differential.rs` I read,
no expected value came from an executor's output.

### Commands run

| Command | Exit |
| --- | --- |
| both archive builds | 0, 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features --no-fail-fast` | 0; 206 passed, 1 ignored |
| the corpus runner on `conformance/cases` | 0; 1746 passed; stepper and native 18 matched, 342 unavailable, 0 failed |
| `conformance/tools/revisions.ps1 -Check` | 0 |
| `coverage::gaps` with `runs` forced onto the stepper | 101; the two failures of B-01 |
| the probe programs on three executors, two quotas | 0 |
| the mutations of B-03, B-05, B-06, B-09, B-11 | as given there |
| both suites without the harness archive | 101; 8 and 15 failures |
| CI run 49385614845, read with `gh` | `test vibra-conformance (ubuntu-latest)` failed; every other job passed |

### Not checked

- `unverified`: B-01 on macOS, and the three notes of step 32.
- `unverified`: that an early `return` releases a held value on native code (old
  `return_leaves_the_activation_and_releases_what_it_holds`). The successor
  checks live size 0, but none of its programs holds a `Str` at that point.
- Of the `HOMES` pairs, the ones on the io module's source, literals, variables,
  `let` and the direct call were compared by name and by the successor's body,
  not by mutation.
- The other pre-existing mutations of reviewer A's scope (the comparison code).
