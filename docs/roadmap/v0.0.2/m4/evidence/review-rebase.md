# M4 gate 1: review of the rebaseline

The review of step [09](../steps/09-review-rebase.md): steps 01 to 08 as
merged, before any instruction is added.

| Reviewer | Model | Scope | Commit read |
| --- | --- | --- | --- |
| A | Astra 6.3 | steps 01, 02, 04, 05, 06, 07; the nine expectations | `696ff3b6` |
| N | Neon 4 | the nine expectations, read without A's result | `0594e2c4` |
| F | Fable 5.2 | steps 03 and 08 | `0594e2c4` |

No reviewer wrote a step it read: Astra built 03 and 08, Neon 01, 04, and
07, Fable 02, 05, and 06. Reviewer N read the expectations Fable built;
reviewer A read them too. `0594e2c4` is the standing branch before step 07
landed; step 07 touches no file in the scope of N or F. The integrator
(Fable 5.2, orchestrating) ruled each finding.

## The questions of the step

| Question | Answer | Evidence |
| --- | --- | --- |
| Does a native crate still decide something the old language decided? | Yes, two places in the bridge | A-10 (the launcher's entry flag), A-11 (the harness's numbered origins) |
| Is anything of the old suites gone without a row? | Yes | A-12 |
| Does `vibra run` behave byte for byte as before the move? | Yes, with two fields pinned too loosely | reviewer F, item 1; F-03, F-04 |
| Can a caller start or release outside the sequence? | Yes: a convention and a narrow scan stop it, no type | F-01 |
| Is any `@targetRun.v2` document written outside the one writer? | No; the scan that guards it is weak | reviewer F, item 1; F-09 |
| Can the differential driver write a case? | No writer found; the read-only test covers three cases | reviewer A, note 04.2; A-14 |
| Does the build identity read anything outside the snapshot? | No; it parses snapshot sources a second time | reviewer F, item 1; F-06 |
| Is there an edge in a manifest that no later step uses? | Two dev edges | A-15 |

## The nine expectations

Reviewers A and N each derived every field of the nine cases from the
chapters before reading the expected files. Both tables are below, whole.
Every value on disk equals both derivations. Two fields have a sentence
that does not fix one value (A-16). The three computed kinds are
recomputed by `slice_fields.rs`, which does not notice a hash that is
absent where one is owed (A-08). One case does not observe what its row
claims (N-03).

## Rulings

`fix`: fixed in step [10](../steps/10-fix-rebase.md), with a test that
fails before the fix. `tabled`: not fixed at this gate, with the owner.
Findings two reviewers made are ruled once.

| Finding | Severity | What | Ruling |
| --- | --- | --- | --- |
| A-01 | blocker | the verifier accepts a scalar of one class under an operation of another | fix: classes are checked through transfers and joins, as 06 "arities and classes" says; the stepper's signature or I2 is brought into agreement |
| A-02 | major | I4 and Q21 ask at every gate what the reserved `Intrinsic` kind cannot give before step 14 | fix: the architecture and Q21 say that a kind is owed its rule, arm, and code at the first gate after the step that makes it emittable |
| A-03 | blocker | observation equality compares grammar values before decoding: `1` and `1u64` differ, a non-string failure message compares equal | fix: decode and validate both under the schema, then set aside only the text of a valid startup failure |
| A-04 | major | two executable cases have no document and cannot be compared | fix: an observation carries the verdict, host event, and diagnostics a case declares, and each declared expectation is compared |
| A-05 | major | a mismatch's executor and first difference are dropped before the report | fix |
| A-06 | blocker | a function with no `#[test]` satisfies an `ATK-` row | fix |
| A-07 | blocker | the architecture tests miss a target-specific edge, a renamed package, a crate alias, and a trait alias | fix: package names and target sections are resolved; aliases of `vibra_ir`, `vibra_host`, and `HostContext` in the native crates are refused |
| A-08 | blocker | a policy hash blanked where one is owed is not reported | fix: owed occurrences are enumerated from the inputs and event shapes |
| A-09, N-01 | blocker | the checker accepts `let … else` over a construction rule 1 proves | fix, in `vibra-types`, with a corpus case: `@pattern.irrefutableLetElse`. None of the nine cases relies on the defect |
| A-10 | major | the launcher's old entry flag decides the exit code; its lines are those of no chapter | tabled: steps 18 (the flag leaves with the descriptor) and 23 (one category table, Q6's line). Step 10 writes both into those guides as tasks |
| A-11 | major | the harness prints numbered origins in an unversioned record | tabled: step 23 (Q7: one `@targetRun.v2` document). Step 10 writes it into the guide |
| A-12 | major | no per-test ledger of what steps 02, 05, and 07 removed | fix: the ledger is a section of the fix document, base `c6d5012c` to the gate, each removed test with its replacement or the step that owns the property |
| A-13 | major | the arithmetic vector test lost its size check | fix: the pair coverage and a count; each signed width's minimum over -1 |
| A-14 | major | the read-only run covers three cases and ignores permission failures | fix |
| A-15 | major | `vibra-lower` and `vibra-build` hold a dev edge to `vibra-diagnostics` nothing uses | fix: removed, with their rows of the table |
| A-16 | minor | `auditTrace.redaction` and a refused startup's `failure.message` have no sentence fixing one value | tabled: Hannah. `@none` is the value when no profile is applied, and no profile exists in this release; the message is outside the contract by 06. Step 10 states both exceptions in step 06's guide; no chapter changes |
| A-17 | minor | 04 lists `target` and then says "on no target" | fix: "on no platform triple" |
| A-18 | minor | the architecture's baseline and step 07's guide describe the tree before the step | fix: both state the present; the six stale names in the M0 native contract too |
| A-19 | major | the parity inventory decides membership from the expected result | fix: from the check |
| N-02 | major | an irrefutable destructuring `let` is a one-arm `Expr::Match` in checked IR; the slice does not list it and step 11 refuses `match` | fix: the slice admits a `match` of one arm whose pattern cannot fail; a `match` of two or more arms keeps its name in the refusal list. Architecture, step 11's guide, and the form list change together |
| N-03 | major | the tail-await case never shows the parent of its tail `await` | fix: the tail `await` awaits a host member directly, so its event carries the parent. The expectation is derived again by a reviewer who did not write it |
| N-04 | minor | the nine cases' stepper and Windows cells say `pending v0.0.3-m1` | fix: `pending v0.0.2-m4` |
| N-05 | minor | three sentences of step 06's guide do not describe the cases; no slice case builds a plan and leaves it | fix the sentences; the unawaited plan is tabled: steps 17 (`ATK-native-plan-build-inert`) and 24 |
| F-01 | major | `start` and `release` are public | fix: private to `vibra-host` outside its `testing` feature, and the scan reads every crate |
| F-02 | major | the diagnostic of a shared ending is private to `vibra-workspace` | fix: one function in `vibra_host::launch`, which `vibra run` calls and step 23 will |
| F-03 | minor | the interpreter's exact diagnostic is patched in by index, and `run_with` over the public interpreter skips it | fix |
| F-04 | minor | `programResult` and the `StartupFailed` row are unpinned | fix |
| F-05 | major | the recorded symbols leave out a startup read | fix, by [Q25](../spec-questions.md#q25-whether-a-startup-read-is-a-symbol-of-the-build): startup operations are symbols |
| F-06 | major | the listed sources come from a second import walk | fix, by [Q26](../spec-questions.md#q26-the-sources-a-build-lists): the import closure of modules, which is the set the check covers |
| F-07 | minor | the `@git` content hash has no code | tabled: the release that admits `@git` dependencies; a `@git` entry is `@tool.unavailable` today |
| F-08 | minor | reachability is walked by two functions | fix: one function in `vibra-ir` |
| F-09 | minor | the scan for a second writer knows two spellings | fix |
| F-10 | minor | step 08's fixed tree is step 06's fixture | fix: the tree is constants of the test |
| F-11 | minor | step 08's guide contradicts chapter 04 | fix the guide |
| F-12 | minor | two public types named `Launch`; `InterpreterFailure` bounds every executor | fix: renamed before steps 30 and 32 name them |

Q25 is an integrator ruling put to Hannah, as Q23 and Q24 are; Q26 is hers.

The reviews follow as the reviewers wrote them, with paths made relative
to the repository.

## Reviewer A

GPT-6.3 Astra · 696ff3b69a9a1a7eda42e5df52bba16e6ec6771a · M4 gate 09 · reviewer A

### Commands and exits

PowerShell in [m4-09a] on `m4/09-review-rebase-a`.

- `git rev-parse HEAD`, `git status --short --branch`, `git log -13 --oneline`, `git show --stat`, `git diff c6d5012c HEAD` with path filters, `git ls-files`, `git diff --check`, PowerShell file reads, comparisons and SHA-256 calculations returned 0. `git grep` and `rg` returned 0 for matches, 1 for empty searches. I repeated path searches with explicit file names after `rg` path errors (2).
- `cargo metadata --locked --offline --format-version 1 --no-deps` returned 0.
- `cargo test --locked --offline -p vibra-conformance --all-features --test it -- architecture_boundary ambient_reads differential coverage::m4` returned 0, 49 passed.
- `cargo test --locked --offline -p vibra-workspace --all-features --test it slice_fields` returned 0, 3 passed.
- `cargo test --locked --offline -p vibra-conformance --all-features --test astraprobe09 -- probe_ architecture_boundary::atk_native_authority_single_path architecture_boundary::the_bridge_carries_no_compiler_ir --nocapture` returned 0, 4 passed. Running that test binary against copied inputs with the two boundary filters and `architecture_boundary::workspace_matches_the_declared_architecture` returned 101 for direct violations and 0 for the disguised equivalents. The authority filter alone returned 101 for a direct implementation and 0 for its alias.
- `cargo test --locked --offline -p vibra-conformance -p vibra-workspace --all-features --test astraverify09 -- probe_ --nocapture` returned 0, 2 observational probes. Probe exits indicate successful measurements. Temporary tests and scratch inputs were removed. No tracked file changed.
- `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` returned 0, 1,745 passed, interpreter 360 matched, stepper and native missing.

[Chapters] use two-digit numbers. M4 references use [architecture], [questions] and [step guides]. Crate names below omit `vibra-` under [crates]. AB denotes [architecture_boundary.rs]. Only the 07 builder report was available for my steps. I checked the notes against the tree. Missing reports prevent checking the original citations, edit chronology and interruptions.

### Findings

**A-01 · blocker · The verifier accepts mismatched scalar classes.** [verify.rs] 215–240, 379–390 checks occupancy and arity. 06:1816–19 requires “arities and classes”. In `InstKind::Op.example()` (exec/src/kinds.rs:232–246), set the first scalar to `I32` and the operation to `Int(Add, I64)`. Both `verify` and `Evaluator::new` succeeded. The mismatch reaches the runtime class check in nexus/src/arith.rs:87–96 and context.rs:708–712. Track classes through transfers and joins, reject before stepping or emitting, and add the rejected twin to exec/tests/it/inst_kinds.rs:489–495. I2 also describes a stronger signature than nexus-eval/src/lib.rs:124, which takes `&Program` and verifies internally. Align that signature or document the actual enforcement.

**A-02 · major · The first gate cannot satisfy I4 as written.** Architecture:465 says “At a gate every instruction has a rule, a stepper arm, and generated code”. Q21:721 says “At each review gate”. Clear the operands of `InstKind::Intrinsic.example()` (kinds.rs:247–265). Zero-argument `StrLength` verifies at verify.rs:391–399. The stepper refuses the kind, as guide 02:151 requires even for the valid example. No partial execution observed. Reconcile the gate language with architecture:367–369 by explicitly excluding the reserved, unemittable placeholder at 09 or removing it until 12. Require the rule in 12:42–47 and both implementations by 14.

**A-03 · blocker · Observation equality gives both wrong answers.** [runner.rs] 433–471, 478–525 projects before schema validation and compares grammar values. 07:1141–43 requires equality “as decoded values”, 06:1491–94 allows “no suffix or with its exact suffix”, and 06:1508 requires `{code: Atom message: Str}`. In reads-twice, changing `invocation: 1u64` to `invocation: 1` reported a difference at event 1. The same happened for `root`. In required-refused, replacing the message string with `7u8` compared equal. Decode under the observation schema, validate both records, then ignore only the text of a valid startup failure. Walk those same typed values for the first difference.

**A-04 · major · Two eligible cases cannot pass the document-only match path.** 07:1132–33 says “however its run ends” and 07:574–75 requires “every other expectation is met”. [differential.rs] 252–269, 413–439 requires a result and an expected file. `observe(Interpreter, Unbounded)` on `V2-RUNTIME-memory-exhausted` gave “produced no result document”. Its case.toml:10–16 expects a host event (07:900). `V2-PROJECT-test-world-operations-charged` case.toml:11–16 expects diagnostics. Its handler produces a test run but no comparison path is declared. Both would fail at line 414. Current interpreter counts use runner status at 357–369. Carry verdict, event and diagnostics through observation and compare each declared expectation. Step 30:50 keeps those operations unavailable on the stepper.

**A-05 · major · The runner loses the mismatch.** 07:1142–43 says “A mismatch names the executor and the first difference.” Change one read's `op` in a copy and trace differential.rs:413–430. The comparison becomes `false` and src/bin/conformance.rs:51–59 prints counts. Runner.rs:415–416 also loses the path. Propagate the case, executor, quota and first difference through the report and test the command output, including an observation error.

**A-06 · blocker · A helper can satisfy a missing attack test.** Guide 04:88–92 requires “a test function named after it”. Conformance/tests/it/coverage.rs:449–480, 1006–1022, 1473–1518 indexes ordinary functions. I supplied `fn atk_astra09_named_helper() {}` without `#[test]`. `resolves("ATK-astra09-named-helper")` returned `Ok("host test atk_astra09_named_helper")`. Use registered test names or check test attributes and module inclusion. Add this negative case beside coverage/m4.rs:121.

**A-07 · blocker · The architecture tests miss equivalent violations.** I11 (architecture:472) requires “Every host operation of native code passes the one broker”. Guide 07:66–79 limits “the modules of `vibra-ir` the bridge may name” and forbids a native `HostContext` implementation. AB:238–239, 270–282, 685–694 reads top-level keys. AB:568–605 and 1485–1494, 1582–1634 depend on literal paths. Direct `vibra-host.workspace = true` in nexus and `use vibra_ir::CheckedProgram;` in bridge failed. Moving the edge under `[target.'cfg(windows)'.dependencies]` or using `broker = { package = "vibra-host", path = "../vibra-host" }` passed. So did `use vibra_ir as ir; use ir::CheckedProgram;` and the grouped self alias. Copying bridge/tests/it/fixture.rs:130–166 into nexus source failed until `HostContext as HC` and `impl HC for Refusing` passed. These were scanner tests on copies. Resolve package names and target sections, and resolve or prohibit crate and trait aliases at this boundary. Keep all four negatives.

**A-08 · blocker · A required policy hash can disappear undetected.** Guide 06:90–95 requires “every occurrence in the document equals the recomputed value”. In a reads-twice copy I set only event 2's grant policy to `""`. [slice_fields.rs] 217–249, 418–444 reported zero differences, three remaining hashes and an acquired directory. The empty string is valid only for a provider without a policy (06:1555–56). Enumerate required paths from the inputs and event shapes, check presence, then compare values. Include one blank policy and one missing repeated seed.

**A-09 · blocker · Proven construction with a fallback is accepted.** 01:783–785 says “With `else` the pattern MUST be refutable”, and 02:1406–09 makes the successful construction pattern irrefutable under rule 1. Change just `[".."]` to `["a.txt"]` in invalid-path main.vib:51, retaining `else`. Snapshot checking gave no diagnostics. [expr.rs] 4975–5005 takes the fallback branch before the construction proof. Apply the proof in both branches and require `@pattern.irrefutableLetElse` here. None of the nine cases needs this defect.

**A-10 · major · The callable launcher still decides the old entry contract.** 06:1857–58 says “An old descriptor's guessed error-variant flag MUST NOT decide how `ExitCode` behaves.” [launcher.rs] 4–9, 20–30, 133–142, 190–203 and bridge/tests/it/exit_codes.rs:98–111 show identical returned variant 1 with `entry_enum(1,0)` versus `(1,2)` giving 0 versus 6 and `@command.program-failed`. Trap status is 5, exhaustion silent 3, refusal 3 with `@tool.incompatibleArtifact` and reason. Guide 05:73 “write the result as before” and :114 “None” miss the diagnostic changes. No supported source route. Remove the flag in 18 and use one category table in 23, returning the actual U8 or Windows 1001–1004 with the code, message and known location (06:1763–76). Correct the launcher comments and tests.

**A-11 · major · The harness exports numbered origins.** Architecture I22:483 says “An origin leaves the process only as a span record”. 06:1545–46 says “Nothing numbers origins.” Bridge/src/harness.rs:315–345, 356–372 writes an unversioned `(record …)` with old atoms, no audit and constant status 0. Bridge/tests/it/hygiene.rs:214–234, 314–320 pins `origin: 2` and `origin: 1` even on a trap. This is the callable test harness. Replace that output with the shared observation, mapped spans and category status in 23. Keep counters separate.

**A-12 · major · Removed suite evidence is incomplete.** Guides 02:193–194 and 05:144–145 require “every removed test” with its replacement or gap owner. Compare `git diff c6d5012c HEAD -- crates/vibra-codegen/tests crates/vibra-nexus-bridge/tests crates/vibra-nexus-eval/tests`. I found no supplied row for codegen/tests/it/object_shape.rs:418 (host symbol order and deduplication), determinism.rs:102 (entry metadata changes object bytes), or bridge/tests/it/hygiene.rs:168 (malformed world exits 2 with empty output). The demo audit and initializer once-only loss at nexus-eval/tests/it/main.rs:340–371 is acknowledged in note 02.9. Guide 02:106 covers the totality consolidation. `git grep -c '#\[test\]' c6d5012c -- 'crates/*-v1/**'` also yields 144 annotations in 25 files (diagnostics 27, host 66, IR 16, native 17, syntax 18). Report 07:43–62 records crate deletion, without a per-test disposition. Supply a base-to-current ledger, including superseded architecture checks, retired contracts and owners for remaining properties (18, 21–23, 26–27). Whether unavailable reports supplied some rows is unverified.

**A-13 · major · The arithmetic test lost its size safeguard.** Architecture:521 requires “one invariant, with its protection removed shown to fail”. Nexus/src/arith.rs:219–317 replaced `points > 10_000` (base:299) with 72 operation/type pairs. Keeping one per pair now suffices. I counted 10,356 exercised vectors and four skipped `DivChecked` overflow answers at :304. Only I64 gets the separate saturating minimum/−1 check at :355–366. Keep the pair check and a count or explicit vector inventory. Account for each signed width and distinguish internal saturation from 06:398 “`overflow` for the signed minimum divided by -1”.

**A-14 · major · The read-only test covers only three run cases.** I20:481 asks for “a run over a read-only copy of the corpus”. Conformance/tests/it/differential.rs:400–413, 441–533 selects three `workspaceRun` cases and disregards permission failures. Inspect `selected` or remove all interpretation handling and this row cannot see it. Check permission changes and run the inventory and all eligible operation shapes on a complete copy with before/after byte and path checks.

**A-15 · major · Two dev edges have no identified use.** Architecture:393–394 freezes “every other edge”. Lower/Cargo.toml:16 and build/Cargo.toml:21 name diagnostics. `rg 'vibra_diagnostics|ByteSpan' crates/vibra-lower crates/vibra-build` finds no Rust use. AB:217 claims build tests construct spans. Guides 11–38 assign neither dev import. BuildError::diagnostic (26:57–63) is production work and cannot rely on a dev edge. Remove the two edges or identify actual test clients, document all test edges below and settle the production diagnostic path before freezing.

**A-16 · minor · Two exact values lack unique prose.** Guide 09:39–42 says “a field with no sentence, or whose sentence allows another value, is a finding”. In all nine `auditTrace.redaction` fields 06:1487 allows “`@none`, or the redaction profile applied”. 06:1655–57 and the shape example at 07:930–947 give no conformance default. Specify `@none` for this profile. In required-refused event 2, any other string also satisfies 06:1508 “text for a person, not part of the contract”. State the exception in 09 as 06's guide:87 does. Require the string, leave its wording free.

**A-17 · minor · Target is ambiguous.** 04:1007–11 lists `target` then says “and on no target”. Change only the target name in the identity preimage and the hash changes. Say “platform triple” in that sentence. Guide 01:40–42 requests a changed example but 04:1026–39 illustrates `@build.v2`, which must retain `triple`. No example edit needed.

**A-18 · minor · The baseline and guide rows misstate what can be checked.** Architecture:27–45 says “On this branch every native crate is compiled against the five `-v1` crates”. Metadata shows none. Guide 07:53–54 says “no file of the tree names one of them” despite roadmap references including M0 native-contract.md:38,81,346–347,434,439 and M4 architecture:37. Update current descriptions and scope the scan to manifests, lock and source as 07:92 does. Correct the impossible or inaccurate rows below to match their actual evidence.

**A-19 · major · Inventory selection trusts the answer under test.** 07:1132–33 defines eligibility by “whose program the check accepts”. [parity.rs] 36–72 can exclude an accepted program based on a stale snapshot. Changing just reads-twice's expected result from `@command.ok` to `@command.diagnostics` selects false at :56 with unchanged source. The ordinary case would fail separately. Derive inventory membership from the check and test independence from the expected result.

### Gate answers and note checks

- **01.1** See A-17. Q1–6 are present at 07:1140–43, 06:1865–67, 04:1005–11, 06:1844–45, 07:1155–59 and 06:1775–76 respectively. Q23 is at 07:1132–33 and Q24 at 04:1014–18. No new registry row or change to chapter 05 found.
- **02.1–3** Exec/src/text.rs prints only. Exec/tests/it/inst_kinds.rs:116–136 checks declaration and print absence sufficiently for this vocabulary. Replace “a parse error” in guide 02:157–158 with that assertion. `IntegerType` cannot express a float (06:386). Retiring `NotAnIntegerType` is sound, but “same set minus the union's” at 02:69–71 misses it. Lower/tests/it/main.rs:42–98 partitions 38 into 29 first forms and nine reached after a binder, closure, construction, target, call or body prerequisite. Lower/src/lib.rs:677–792 exercises the nine. Amend 02:148 accordingly.
- **02.4–9** Both bridge test changes and codegen's stepper edge are real. The merged graph is below. The division trap claim is stale (hygiene.rs:229 now `invalidHostValue`), admission.rs:13 is blank and the prior native exception is gone (AB:430–445). The six M0 and one M4 references remain (A-18). Once-only is genuinely unobserved. Restore a countable effect at both quotas in 21–22 (A-12).
- **04.1 / Q23** I independently checked all 367 candidate cases using source check plus module set and entry, shared snapshot plus `prepare_target`, or `WorkspaceCheckHandler`. Accepted/rejected counts were 213/0 interpret, 27/2 workspaceRun, 120/5 workspaceTest. Zero differences from [parity.rs] 36–129 and the 360 rows. The fallback is necessary for the diagnostics-only test. Memory exhaustion takes the host-event shortcut. See A-19 for independence.
- **04.2–3** One engine (coverage.rs:364–386, 539–595, 992–1024, coverage/m4.rs:72–115), with A-06's false positive. A-04 distinguishes missing actual from missing expected. I found no case writer in differential.rs:233–275, parity.rs:76–129 or the handlers. Capture is shared, execution uses the case world and the three-copy test preserved bytes. A-14 limits the evidence.
- **05.1–2** No retired arithmetic trap, object kind or executable host row found. The claim that lowering already guards divisors (nexus/src/arith.rs:25–30) is premature while lower/tests/it/main.rs:79–98 verifies refusal. Describe it as an operand precondition. Internal Div/Rem have a defect on invalid operands, separate from source checked operations (arith.rs:130–180, 296–304, context.rs:708–712). Nexus/src/store.rs:1066–1170 reads str, atom, bytes, list and dict through native rows. Tuple, record, variant, wrapper and function use store cells and a negative native check. Reword “each object kind … through `vibra-native`” (05:106).
- **05.3–9** A-10–11 cover the surviving entry decisions. Process entry.rs:34–41 and launcher.rs:234–244 intentionally return 3 for an admitted descriptor without executing or printing (05:73–76). All native manifests have shed v1. Hygiene.rs:351–423, 429–451 checks routine names and literal lines. Even an unrelated new routine in 14 breaks it. Keep structural checks, add an instrumented request count and relax exact spelling. A-13 covers vectors. ambient_reads.rs:52 now correctly names stderr. Interruption history unverified.
- **06.1–7** Guide 06:139 “false at both awaits” reaches only the first. At :141 `readOnce` turns the typed error into 3 before `main`. Correct both. The unawaited control is outside the nine (rules.tsv:1293, `V2-RUNTIME-plan-built-not-run`). Architecture:67–79 covers `isCode`, `passed`, `readBoth`, direct predicate calls, fn guards and tail await. Risk 11 at :611 understates that set. Optional absence is a positive startup test with application failure 4. See A-09 for the neighboring checker bug. I derived the fields before reading the expectations. I cannot verify the builder's printing or editing history.

### Step 07 graph and rulings

AB and Cargo agree on the checked-in inter-crate sets. The table below separates normal and dev dependencies. The later-step column names use, including tests kept in service. I found no cycle or path back from workspace or CLI.

| AB row | Normal | Dev | Evidence against architecture:397–415 and guides 11–38 |
|---|---|---|---|
| 137 exec | ir | diagnostics | kinds.rs:257, tests/it/fuzz.rs:13, step 12. Section 2 groups diagnostics with normal edges. |
| 144–153 lower | exec, ir | workspace, nexus, nexus-eval, host, diagnostics | lib.rs:39–40, 11:62–64 checks and steps, 25:72 exercises broker. Diagnostics extra, A-15. |
| 160 nexus | ir, native | none | arith.rs:32, store.rs:158, steps 12, 15, 17, 21. |
| 167–175 nexus-eval | exec, ir, nexus | host, diagnostics | lib.rs:21–28, 21:75 tests broker. Extra diagnostics used at tests/it/main.rs:15. |
| 186–195 nexus-bridge | ir, nexus, host | diagnostics, exec, nexus-eval | abi.rs:11–13, 18 and 23:28–30. Three extra test edges used at admission.rs:4, stepper.rs:6,12,57 for 14–22. Cargo.toml:31 enables its own library feature. |
| 203–211 codegen | exec, ir, nexus-bridge | nexus-eval, diagnostics | function.rs:18–24, totality.rs:8, 14–22. Extra diagnostics used at programs.rs:4. |
| 219–229 build | codegen, exec, lower, ir, host, workspace | diagnostics | error.rs:48–52, pipeline.rs:5–7,65, 26:43–63 prepares, encodes and builds, 27 links. Extra diagnostics, A-15. |
| 35–52 conformance | diagnostics, fmt, interp, resolve, syntax, types, workspace plus build, exec, host, lower, nexus, nexus-eval | ir | M3 handlers and tests retained. 30:22–26,38–44 uses lower, exec, host, nexus and evaluator. 31:36–44 uses build. |
| 27–31, 55–133, 234 remaining M3 | diagnostics, actors and fs-scope have none. Syntax → diagnostics. Fmt, resolve → diagnostics, syntax. Schema, ir → diagnostics. Interp → diagnostics, ir. Native → ir. Types → diagnostics, interp, ir, resolve, syntax. Host → diagnostics, fs-scope, ir, syntax. Workspace → diagnostics, fmt, fs-scope, host, interp, ir, resolve, syntax, types. CLI → diagnostics, schema, workspace | types → fmt, CLI → fs-scope, host self feature | Existing compiler, checking, interpretation, project, provider and CLI paths. No new edge owed by 11–38. |

**07.1–4** No active ambient scan lost. Compare 0594e2c4 with HEAD at ambient_reads.rs:24,52,172–190 and ambient_reads/scan.rs:8–33. The deleted provider's `std::fs` witness left, the scan remains and live stream witnesses are checked. `external::IntegerType` encodes Nexus scalar ABI vocabulary (abi.rs:12–13, AB:1468–1479). The narrowed normal, build and dev split in 07:70–79 agrees with I11. A-07 limits its enforcement. Coverage/m4.rs:25–33 correctly assigns `@runtime.invalidCheckedProgram` to host evidence (06:1784,1796, hygiene.rs:244–269). The row arrived in 07. Historical red CI between 05 and 07 is unverified.

### Nine expectations, field by field

Each case below abbreviates [V2-RUNTIME-slice-*]. Read both tables together. Each grouped row applies separately at every matching index in every listed case. H means hand-derived, C computed. Sources are each tree's `src/app/main.vib` (line numbers below), `project.vibon`:1 and `world.vibon`:2–5. Event indices are zero-based. Read pairs give invocation/parent. Hashes show eight hex digits for space. I compared all digits.

| Case | Field | Kind | Chapter sentence and input | Verdict |
|---|---|---|---|---|
| R reads-twice | result ok, applicationCode 0, reads 4/3 and 6/5, revision c86c419b | H, revision C | 06:175 “Each `await` is a new invocation.” Lines 40–43,51–61 run the same plan twice. | Exact, 21 hashes |
| T tail-await | ok, 0, reads 5/4 and 7/6, 8ced62bd | H, revision C | 06:1532–33 “whose parent is the invocation whose body performed it”. Lines 51–56,65 insert readBoth 3. | Exact, 21 |
| G guard-refuses | programFailed, 7, no reads, e28eda18 | H, revision C | 06:123–24 “The body and the `ensures` are both skipped.” Lines 37,52–55 return first. | Exact, 9 |
| E exit-guard-replaces | programFailed, 9, reads 4/3 and 6/5, 967dfbce | H, revision C | 06:132–34 “`V` is not checked again”. Lines 29–31,61 compare 0 to 1. | Exact, 21 |
| F file-missing | programFailed, 3, read 4/3 only, c86c419b | H, revision C | 06:1433–34 “An absent file is `notFound`.” 06:56–57 “remaining statements are skipped.” Lines 40–42,53–55. | Exact, 16 |
| I invalid-path | programFailed, 2, no reads, 8e11ae63 | H, revision C | 03:541–42 “rejected if it is `.` or `..`”, 06:144 “it returns `Result.err(error: E)`”. Lines 51–53. | Exact, 9 |
| D required-refused | operationalFailure, absent code, no entry, c86c419b | H, revision C | 04:559–60 “A refused required leaf stops the sequence”. 05:491 “tool, host, or startup failure, or memory exhaustion”. | Exact, 6 |
| O optional-absent | programFailed, 4, no reads, 2a1663d0 | H, revision C | 06:1720 “An optional grant that is refused is bound to `Option.none()`.” Lines 51–53. | Exact, 6 |
| L limit-exact | ok, 0, reads 4/3 and 6/5, dd22488b | H, revision C | 03:639–41 “refused if any would pass its bound”. Exactly two on notes, lines 53,57. | Exact, 21 |

A means all nine, B means R T G E F I L, X means R T E L F. In X, event 3 always occurs and event 4 occurs except F. `D(m.N,args)` below abbreviates a declared type, independent of case D.

| Case | Field in target-run.vibon and derived value | Kind | Chapter sentence | Verdict |
|---|---|---|---|---|
| A | format `@targetRun.v2`, result `@command.` plus first table, applicationCode U8 or absent, trap absent | H | 07:914–920 “the code the entry returned; absent when it did not return”, “the defect trap that ended the run”. 06:1757–63 “A non-zero code maps to `@command.programFailed`”, 05:487 “completed and succeeded”. | Exact |
| A | stdout and stderr each `{kind: @bytes values: []}` | H | 07:917–18 “every byte the program wrote”, 06:850 “list of `U8` literals”. No writes. | Exact |
| A | startup[0] binding @args status @released, [1] @notes @released in B, @refused in D O. Only D [1].failure @grant.requiredUnavailable | H | 07:919,923–26 “one per processed leaf”, “`@released` for a leaf that was acquired”, “present exactly when this leaf stopped startup”. 04:537–44 “ready when every leaf in its `after` list is processed”. | Exact |
| A | auditTrace.format @auditTrace.v2, target @app, drivers[0] and every host driver {provider @hostWorld.v2, version "0.0.2"} | H | 07:921 “the run's whole trace”, 06:1482–85 “the binary target”, “each pair once”, “the release of the toolchain that ships the driver”, 05:720–21 “release `0.0.2`”, 06:1520 “the bound driver”. | Exact |
| A | auditTrace.revision per first table | C | 06:1483 “the workspace revision of the source that ran”, 05:659–77 “exact input bytes”. | Exact |
| A | auditTrace.redaction @none | H | 06:1487 “`@none`, or the redaction profile applied”. | A-16 |
| B, D O | policies has one key in B, empty dict in D O. Value format @scopePolicy.v1, family @filesystem, expression kind @fileRule, root @notes, prefix [], depth @tree, actions [@read], names {kind @suffix, value ".txt"} | H | 06:1486 “every policy a grant projection refers to”, 03:469–76 “a record of `format`, `family` … and `expression`”, :479 “`root` names the grant leaf”, :485–91 “`@suffix` with `value`”, “sets sorted, each element kept once”. Recipe already normal. | Exact |
| B | policies key and every notes grant.policy 7c5a3b88 | C | 03:493–96 “SHA-256 of the canonical bytes of the normalized `@scopePolicy.v1` document, with no prefix bytes”. | Exact |
| A | events ordered 0 @startup, 1 @host, 2 @startup then listed reads only | H | 06:1510 “One `@startup` event is appended for each processed leaf”, :1687–89 “in acquisition order”, :1661 “after each completed call”. 04:505–08 “read once, at startup”. | Exact |
| A | 0 and 2 kind @startup, binding/provider @args/@host.env.args, @notes/@host.fs.directory. Status @acquired with grant except D O event 2 @refused without grant | H | 06:1503–07 “the leaf's atom”, “the issuer's atom”, “present when acquired”. 04:494,499,555, 06:1459–64 “a virtual directory that is absent is a refusal”. | Exact |
| A | Only D event 2.failure {code @grant.requiredUnavailable, message "the world holds no directory /missing"} | H | 06:1508 “present exactly when this leaf stopped startup”, “`@grant.requiredUnavailable` for a refused required leaf”, “text for a person”. | Shape and code exact, wording A-16 |
| A, B | grants at 0,1 for @args and B at 2 and each read for @notes. issuedBy.kind @binding, leaf corresponding atom. root 1,2 respectively. Args policy "" | H | 06:1571–72 “`{kind: @binding leaf: L}`”, :1564–67 “numbered from 1 in issue order”, :1556 “empty string for a provider without a policy”. | Exact |
| A, B | rights[0].path @std.env.EnvReadArgs or @std.fs.DirReadText respectively. limits absent except L notes projections {invocations 2u64} | H | 06:1556–61 “the operation interface it permits”, “absent when no bound is set”, “never a remaining amount”. 04:494,499 fixes provider rows. | Exact |
| A | 1 kind @host, invocation 1, no parent, phase @startup, op "env.readArgs", args [], no origin | H | 06:1515–23 “absent for a startup read”, “`@startup` for a read a recipe performs”, :1530–31 “startup reads of the recipes come first”, :990 “none”, :1546–47 “omits its optional `origin` field”. No source await. | Exact |
| A | 1.result kind @enum, typeInfo D(result.Result,[{kind @list, arguments [D(str.Str,[])]},D(env.EnvError,[])]), variant @ok, payload.value {kind @list, values ["/notes"]} or ["/missing"] in D O | H | 06:990 “`Result(List(Str) EnvError)`”, :1184 “returns the program's arguments in their original order”, :852 “encoded elements in order”, :855 “case's encoded fields in declaration order”. | Exact |
| X | 3 and where present 4 kind @host, phase @entry, op "fs.readText", invocation and parent per first table | H | 06:1515–19 “`@entry` otherwise”, “the exact registered wire symbol”, :984 “`fs.readText`”, :1526–33 “Every started `await` takes the next ordinal”. Entry 2 has no host event of its own. | Exact |
| X | each read origin {sourceId "src/app/main.vib", start 837, end 869} | H | 04:316 “project-relative paths with `/` separators”, 06:1521 “of the `await`”, :1545 “half-open byte offsets of the node”. Counted line 40's `await DirReadText.read(notes at)`. | Exact |
| X | each read args[0] kind @wrapper, typeInfo D(fs.RelativePath,[]), value {kind @list, values ["a.txt"]} | H | 06:1523 “a path as the program wrote it”, :984 “`at: RelativePath`”, :856 “the encoded representation”, :852 “encoded elements in order”. [fs.vib] 44–45 defines List(Str). | Exact |
| X | each read result kind @enum, typeInfo D(result.Result,[D(str.Str,[]),D(fs.FsError,[])]). R T E L variant @ok payload.value "hello" | H | 06:1524 “complete `Result` value”, :984 “`Result(Str FsError)`”, :1029 “A whole-value text read decodes UTF-8”, :1405–06 “holds its UTF-8 bytes”, :842 “canonical string literal”. 03:559–61 permits suffix. | Exact |
| F | 3.result.variant @err, payload.error kind @enum, typeInfo D(fs.FsError,[]), variant @notFound, no payload | H | 06:1434 “`notFound`”, :997–1002 “fieldless cases”, :855 “only for a case that has fields”. [result.vib] 4–6 fixes `ok.value` and `err.error`. | Exact |
| A | Every D has kind @declared, path @std.m.N, arguments as listed. Nested list type has kind @list and arguments, no seed | H | 06:699–706 “a canonical atom path”, “in parameter order, written even when empty”, “list holding the element `T`”. | Exact |
| A | All rights and D seeds where present. EnvReadArgs c7078803, DirReadText 8897f166, Result b1383946, Str 29dc0596, EnvError 084f02af, RelativePath bbbe2bb2, FsError 3e8b6b5b | C | 06:694–97 “`seed` is the identity string”, 02:169–79 “six byte strings, each preceded by its length as a big-endian 64-bit integer”. | Exact |

I independently framed project, source and toolchain records, hashed the normalized policy and used `std`, `0.0.2`, module, empty owner, declaration kind and name for the seven identities. All 130 occurrences agree. slice_fields.rs:128–178, 201–305, 382–444 recomputes the three kinds, including independent DirReadText and policy preimages even for D and O, where neither appears. Lines 447–474 mutate digits. The separate 64 KiB and ordinal checks passed. D's case.toml:16–20 additionally names the recipe span `project.vibon` 283..561, consistent with 04:565–67 “the record that is the value of the leaf's entry”. No hand-derived field was classified as a fourth computed kind.

## Reviewer N

- **Model:** `gemini-4-neon` (Reviewer N, finding prefix `N`)
- **Worktree:** `` (branch `m4/09-review-rebase`)
- **Commit read (`git rev-parse HEAD`):** `0594e2c45cc4200e3296914406e10b3645ddea8d` (`M4 step 08: build-identity`)
- **Scope:** `conformance/cases/RUNTIME/V2-RUNTIME-slice-*` (nine cases), `crates/vibra-workspace/tests/it/slice_fields.rs`, `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md`, `docs/spec/`, and notes 1–7 under "Step 06" in `gate1-notes.md`.

### Commands run

| # | Command (PowerShell, in `.worktrees\m4-09`) | Exit code | Notes |
| --- | --- | --- | --- |
| 1 | `git rev-parse HEAD; git log --oneline -n 15; git status -s` | `0` | HEAD `0594e2c45cc4200e3296914406e10b3645ddea8d`; clean tree |
| 2 | `git branch --show-current; git log --oneline -n 5` | `0` | `m4/09-review-rebase` |
| 3 | PowerShell byte-offset check of `await DirReadText.read(notes at)` in all 9 `tree/src/app/main.vib` files | `0` | LF-only (`cr=False`), `start=837`, `end=869` in all 9 cases |
| 4 | PowerShell SHA-256 preimage derivation of the 7 stdlib declaration seeds (`02-type-system.md:169-178`) and `@notes` policy hash (`03-effects.md:493-496`) | `0` | Run before opening any expected file; all 8 digests match |
| 5 | PowerShell SHA-256 preimage derivation of `stdlib/manifest.vibon` canonical digest and all 9 workspace revisions (`05-tooling.md:659-725`) | `0` | Run before opening any expected file; all 9 revisions match |
| 6 | PowerShell span check of bytes `283..561` in `V2-RUNTIME-slice-required-refused/tree/project.vibon` and `git show --stat a7fd74e2` | `0` | Exact `@notes` recipe record `{provider: @host.fs.directory ... after: [@args]}` |
| 7 | `cargo test --locked --offline -p vibra-workspace --all-features slice_fields` | `0` | 3 passed, 0 failed (`atk_slice_computed_fields`, `the_exhaustion_limit_admits_the_fixture`, `an_expectation_that_numbers_the_entry_one_is_not_the_run`) |
| 8 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | `0` | 1745 passed, 0 failed, 0 unknown, 0 unavailable; `interpreter: 360 matched, 0 pending, 0 failed` |
| 9 | `cargo run --locked --offline -p vibra-cli -- --format json --workspace <temp> check` on Note 6 three-line program | `0` | Returned `"status":"passed","result":"@command.ok","diagnostics":[],"payload":{"accepted":true,"obligations":[]}` |
| 10 | `cargo test --locked --offline -p vibra-conformance --all-features` | `101` | 156 passed, 1 failed (`coverage::m4::m4_coverage`: `@runtime.invalidCheckedProgram`, pre-step-07 standing state noted in `gate1-notes.md:153-157`) |
| 11 | `git diff --check; git status -s` | `0` | Clean worktree, no tracked file changed |

---

### Clean areas (looked for defects and found none)

- **All nine `@targetRun.v2` expectations and `case.toml` expectations:** Every hand-derived field and every computed field across all nine `conformance/cases/RUNTIME/V2-RUNTIME-slice-*/target-run.vibon` files and `case.toml` files was derived from `docs/spec/01`–`07` before opening any expected file, and every single value matches the file on disk with zero discrepancies (see the unified table below). No field is left unfixed by a chapter sentence (the sole uncompared text, `events[2].failure.message` in `V2-RUNTIME-slice-required-refused/target-run.vibon:37`, is explicitly placed outside the contract by `docs/spec/06-runtime.md:1508` and projected away by `docs/spec/07-diagnostics-and-conformance.md:1141-1142`).
- **`crates/vibra-workspace/tests/it/slice_fields.rs` recomputation of computed fields:** Checked lines `1–520`. All three computed kinds named in `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:83-85` are genuinely recomputed from the case's inputs without running any program and without comparing any field against itself:
  1. `auditTrace.revision` (`Kind::Revision`, `slice_fields.rs:170-178,203-209,277`): recomputed via `capture(&directory.join("tree"))` + `workspace_revision(&snapshot.revision_records())`. Also independently verified here from raw SHA-256 over `docs/spec/05-tooling.md:659-725`.
  2. Every `seed` (`Kind::Seed`, `slice_fields.rs:128-140,217-235,279-286`): recomputed from `stdlib/manifest.vibon` (`package.name`, `package.version`) via `StdlibIdentity::seed(module, kind, name)`, distinguishing `@type` (`kind: @declared`) from `@interface` (entity reference record in `rights`). Additionally, `dir_read_text_identity` (`slice_fields.rs:319-328,396-443`) independently hashes the `docs/spec/02-type-system.md:169-178` preimage with `sha2` alone and asserts equality with both `StdlibIdentity::seed` and every `@std.fs.DirReadText` occurrence (and absence when `@notes` was not acquired). All 7 stdlib seeds were also independently recomputed here from raw SHA-256 preimages.
  3. Every `policy` hash (`Kind::Policy`, `slice_fields.rs:144-160,239-247,259-265,278`): recomputed from `tree/project.vibon`'s `@notes` recipe via `vibra_host::policy::decode_value` + `vibra_host::policy::hash`, covering both `auditTrace.policies[i].key` and every non-empty `grant.policy`. Additionally, `sha256(DIRECTORY_POLICY.as_bytes())` (`slice_fields.rs:58,400,410-443`) hashes the hand-written canonical bytes of `docs/spec/03-effects.md:493-496` with `sha2` alone and asserts equality with both `policy::hash` and every `Kind::Policy` occurrence (and absence when `@notes` was not acquired).
  - The negative mutation check (`slice_fields.rs:450-474`) mutates one hex digit of `DirReadText`'s seed, the policy hash, and `auditTrace.revision` in turn in `V2-RUNTIME-slice-reads-twice/target-run.vibon` and verifies each mutation is reported alone under its exact field path.
  - The exhaustion-limit test (`slice_fields.rs:482-491`) confirms `V2-RUNTIME-slice-reads-twice` passes at `EXHAUSTION_LIMIT = 64 * 1024` bytes with `CommandResult::Ok` and decoded equality with `target-run.vibon`.
  - The entry-ordinal negative test (`slice_fields.rs:498-519`) confirms that shifting the entry ordinal from `2` to `1` (`4->3, 3->2, 6->5, 5->4`) fails `decoded_eq` against the run.

---

### Findings

#### `N-01` — `blocker`: Checker accepts `let … else` on an irrefutable constant-construction pattern instead of reporting `@pattern.irrefutableLetElse` (Note 6)

- **File and line:**
  - `crates/vibra-types/src/check/expr.rs:4976-5013`
  - `crates/vibra-types/src/check/expr/guards.rs:251-288`
  - `crates/vibra-types/src/check/contract/obligations.rs:22-65`
- **Specification sentences broken:**
  - `docs/spec/02-type-system.md:1406-1409`: *"A `let` pattern `Result.ok(value: x)` over a construction is irrefutable only when rule 1 proves that construction succeeds; otherwise, whatever the reason, it is `@pattern.refutableBinding`."*
  - `docs/spec/01-source-language.md:783-786`: *"Without `else` the pattern MUST be irrefutable. With `else` the pattern MUST be refutable, and an irrefutable pattern with `else` is `@pattern.irrefutableLetElse`."*
  - `docs/spec/02-type-system.md:1158-1159`: *"A refutable pattern where an irrefutable one is required is `@pattern.refutableBinding`; an irrefutable pattern in a `let … else` is `@pattern.irrefutableLetElse`."*
  - `docs/spec/07-diagnostics-and-conformance.md:318`: *"a `let … else` whose pattern cannot fail | `@pattern.irrefutableLetElse`, the pattern"*
- **What happens:** At `crates/vibra-types/src/check/expr.rs:4981`, when `fallback` is `Some(_)`, the checker checks only structural type coverage (`self.irrefutable(&typed.cover, ty, pattern_span)`), which returns `Some(false)` for `Result.ok(value: _)` over `Result(RelativePath ScopeError)`, and immediately returns `Some(Task::Body(...))` on line `4996` without calling `self.construction_pattern(...)`. Consequently, for the exact same pattern and initializer `RelativePath(["a.txt"])`, the checker treats `Result.ok(value: _)` as **irrefutable** without `else` (via `GUARD-1` in `obligations.rs:36-42`) and simultaneously as **refutable** with `else` (accepting it with no diagnostic).
- **Smallest input that shows it (3 lines, verified with `vibra check` returning `@command.ok` and `diagnostics: []`):**

```vibra
use @std.fs.RelativePath enduse
fn f returns n: U8 do
  let Result.ok(value: _) be RelativePath(["a.txt"]) else return 1u8 endlet return 0u8 endfn
```

- **Proposed fix:** In `crates/vibra-types/src/check/expr.rs:4981`, when `fallback` is `Some(_)` and `irrefutable == Some(false)`, call `self.construction_pattern(...)` to record a `let … else` pattern site (e.g., adding a `has_else: bool` field to `Site::Pattern` or a `Site::LetElsePattern` variant). In `crates/vibra-types/src/check/contract/obligations.rs:22-65`, when `GUARD-1` evaluates `matches(pattern, value)` to `Outcome::Value(Value::U8(1))` for a `let … else` site, emit `DiagnosticCode::PatternIrrefutableLetElse` at `span` (and on `Outcome::LimitReached`, emit `@tool.limitExceeded` at the predicate). Add a focused corpus case beside `V2-CONTRACT-constant-construction-ok`.

---

#### `N-02` — `major`: All nine slice programs emit `Expr::Match` in checked IR for irrefutable `let` destructuring, colliding with the slice table and step 11's refusal of `Expr::Match` (Note 4)

- **File and line:**
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-*/tree/src/app/main.vib:13` (`let ExitCode(value) be code endlet`, in all 9 cases)
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-*/tree/src/app/main.vib:51` (`let Result.ok(value: at) be RelativePath(["a.txt"]) endlet`, in 7 cases; `:64` in `tail-await`; `:54` in `optional-absent`)
  - `crates/vibra-types/src/check/expr.rs:5023,5233-5244`
  - `docs/roadmap/v0.0.2/m4/architecture.md:61-80,611`
  - `docs/roadmap/v0.0.2/m4/steps/11-lower-core.md:57,83`
- **Architecture/guide sentences broken:**
  - `docs/roadmap/v0.0.2/m4/architecture.md:61-63,69`: *"The slice is the set of checked-IR forms the fixture of Q10 needs. It is closed: the lowering holds it as one list, and every `Expr` variant, call target, construction, and body kind outside it has a name in the refusal list."* / *"a `let … else` and a pattern of one case or one wrapper | a variant test, a branch, cell reads"* (does not list `Expr::Match`).
  - `docs/roadmap/v0.0.2/m4/steps/11-lower-core.md:83`: *"`ATK-native-refused-before-lowering` | negative | a program whose third reachable function holds a `match`; the lowering instrumented to count allocated functions | the refusal names the form; the count is zero"*
  - `docs/roadmap/v0.0.2/m4/architecture.md:611` (Risk 11): *"the fixture's guards use a `Bool` parameter and `u8.equal`"* (the fixture's guards also call the source `fn` `isCode` and sit on `fn`s `passed` and `finished`, though `steps/19-lower-guards.md:71` already covers a guard predicate calling a `fn`).
- **What happens:** In `crates/vibra-types/src/check/expr.rs:5015-5025,5233-5244`, every irrefutable `let` whose pattern is neither `_` nor a bare variable binding produces `Piece::Destructure`, which lowers to a one-arm `IrExpr::Match` (`Expr::Match`), NOT `IrExpr::Let` or `IrExpr::LetElse`. Therefore every one of the nine slice programs contains `Expr::Match` in checked IR (in `isCode` for `let ExitCode(value) be code endlet`, and in `main` for `let Result.ok(value: at) be RelativePath(["a.txt"]) endlet`). When step 11 splits `form::ALL` into `SLICE` and `REFUSED` (`crates/vibra-lower/src/lib.rs:88-89` has `MATCH = "Expr::Match"`) and keeps `Expr::Match` refused as `11-lower-core.md:83` requires, `vibra-lower` will refuse all nine slice cases before lowering.
- **Smallest input that shows it:**

```vibra
use @std.process.ExitCode enduse
fn isCode takes {code: ExitCode expected: U8} returns same: Bool do
  let ExitCode(value) be code endlet
  return Equatable.equal(value expected)
endfn
```

- **Proposed fix:** Before step 11 begins, reconcile `docs/roadmap/v0.0.2/m4/architecture.md:64-80` ("The slice"), `architecture.md:611` (Risk 11), and `docs/roadmap/v0.0.2/m4/steps/11-lower-core.md:57,83`: either admit one-arm `Expr::Match` over a wrapper or case pattern in the slice (and give multi-arm `match` its own distinct entry in `form::ALL` if `match` is to stay refused, or admit `Expr::Match` in `SLICE` and change `ATK-native-refused-before-lowering` to use a form genuinely outside the slice such as `Expr::If` or `Expr::Lookup`).

---

#### `N-03` — `major`: `V2-RUNTIME-slice-tail-await` does not observe the `parent` of its tail `await` in `@auditTrace.v2`

- **File and line:**
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/tree/src/app/main.vib:46-57`
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/case.toml:5`
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/target-run.vibon:56-65`
  - `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:138`
  - `docs/roadmap/v0.0.2/m4/architecture.md:471` (Invariant I10)
- **Specification/architecture sentences broken:**
  - `docs/roadmap/v0.0.2/m4/spec-questions.md:695-698` (Q14): *"The parent of an invocation is the ordinal of the invocation whose body performed the `await`, read before the activation is replaced, so a tail `await` and a plain one record the same parent."*
  - `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:138`: *"the second await as `return await plan` inside a procedure that is itself awaited | the trace's parents are those of the awaiting bodies"*
  - `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/case.toml:5`: *"a tail await inside an awaited procedure records the parent of the body that awaited; the reads are invocations 5 and 7 under the plans 4 and 6"*
- **What happens:** In `V2-RUNTIME-slice-tail-await`, `main` (invocation `2`) awaits `readBoth` (invocation `3`, parent `2`). Inside `readBoth`, `return await plan` tail-awaits `readOnce` (invocation `6`, parent `3`). Because `readOnce` is a source `proc`, invocation `6` produces no `@host` event; instead, `readOnce`'s body performs a **non-tail** `await DirReadText.read(notes at)` (invocation `7`, parent `6`). Thus invocation `6`'s `parent` (`3`) never appears in `target-run.vibon`. An executor with the exact Q14 tail-call parent defect (popping `readBoth`'s frame before reading `parent`, assigning invocation `6` parent `2` instead of `3`) still assigns invocation `6` ordinal `6`, still emits `invocation: 7u64, parent: 6u64` on Event 4, and passes `V2-RUNTIME-slice-tail-await`.
- **Smallest input that shows it:** `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/tree/src/app/main.vib:46-57` and its `target-run.vibon:56-65` (the only recorded parents in the trace are `4u64` and `6u64`, both of non-tail `await DirReadText.read` calls inside `readOnce`; `3u64`, the parent of `return await plan`, appears nowhere in the trace).
- **Proposed fix:** Either (a) make the tail `await` directly await `DirReadText.read(notes at)` (for example, through a helper `proc readDirect` whose body is `return await DirReadText.read(notes at)` called inside `readOnce` or `readBoth`, so the tail `await`'s own `parent` appears on the `@host` event in `@auditTrace.v2`), or (b) reword `V2-RUNTIME-slice-tail-await/case.toml:5`, `06-slice-fixture.md:138`, and `architecture.md:471` so they do not claim `V2-RUNTIME-slice-tail-await` observes the tail `await`'s parent (leaving that invariant solely to `ATK-native-tail-await-parent` [17]).

---

#### `N-04` — `minor`: `conformance/native-parity.tsv` attributes `stepper` and `windows` of the nine M4 slice cases to `v0.0.3-m1` instead of `v0.0.2-m4`

- **File and line:** `conformance/native-parity.tsv:180-188`
- **Specification/roadmap sentences broken:**
  - `docs/spec/07-diagnostics-and-conformance.md:1156-1159`: *"The parity inventory is `conformance/native-parity.tsv`: one row per executable case, one column for the stepper and one per platform, each cell `matched` or `pending` with its owner."*
  - `docs/roadmap/v0.0.2/m4/spec-questions.md:408-409`: *"A cell is `matched` or `pending`, and `pending` is followed by the milestone that owns the gap, such as `pending v0.0.3-m1`."*
  - `docs/roadmap/v0.0.2/m4/README.md:251`: M4 exit evidence assigns matching the nine slice cases on the stepper (step 30) and Windows executable (step 31) to `v0.0.2-m4`, not `v0.0.3-m1`.
- **Smallest command that shows it:** `rg V2-RUNTIME-slice- conformance/native-parity.tsv` prints `pending v0.0.3-m1` in columns 2 (`stepper`) and 3 (`windows`) for all nine rows (`lines 180-188`).
- **Proposed fix:** Update columns `stepper` and `windows` of `conformance/native-parity.tsv:180-188` from `pending v0.0.3-m1` to `pending v0.0.2-m4` (keeping `linux` and `macos` as `pending v0.0.3-m2`), until steps 30 and 31 turn them `matched`.

---

#### `N-05` — `minor`: Step 06 guide wording mismatches in `guard-refuses`, `file-missing`, and the unawaited-plan position (Notes 1, 2, 3)

- **File and line:** `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:128,139,141`
- **Guide sentences broken / inconsistent with the landed cases:**
  - `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:139`: *"`V2-RUNTIME-slice-guard-refuses` | negative | `wanted` false at both awaits"* — in `V2-RUNTIME-slice-guard-refuses/tree/src/app/main.vib:52-57`, `main` returns `first` (`ExitCode(7u8)`) on the first non-zero result, so the second `await` is never reached.
  - `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:141`: *"`V2-RUNTIME-slice-file-missing` | negative | a world without the file | the typed error reaches `main`, which returns its code"* — in `V2-RUNTIME-slice-file-missing/tree/src/app/main.vib:40-43`, `readOnce` handles `Result.err(error: FsError.notFound())` and returns `ExitCode(3u8)` to `main`; the `Result.err` does not reach `main`.
  - `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:128`: *"against: a plan built and never awaited gives no event"* — no row in the Test Matrix (`06-slice-fixture.md:135-147`) and none of the nine slice cases builds a plan without awaiting it. `conformance/cases/RUNTIME/V2-RUNTIME-plan-built-not-run` does not cover this position for M4: it is a `workspaceTest` case (`case.toml:4`, `pending v0.0.3-m1` on both stepper and Windows) whose `proc spin` (`tree/src/app/main.vib:1-7`) performs no host operation at all.
- **Smallest evidence:** `conformance/cases/RUNTIME/V2-RUNTIME-slice-guard-refuses/tree/src/app/main.vib:52-60`, `conformance/cases/RUNTIME/V2-RUNTIME-slice-file-missing/tree/src/app/main.vib:40-43`, and `conformance/cases/RUNTIME/V2-RUNTIME-plan-built-not-run/case.toml:4` + `tree/src/app/main.vib:1-7`.
- **Proposed fix:** Reword `06-slice-fixture.md:139` (`wanted` false on the plan; the first `await` returns consequence `7` and `main` returns it without reading the file), reword `06-slice-fixture.md:141` (`readOnce` handles `FsError.notFound()` and returns code `3` to `main`), and either note in `06-slice-fixture.md:128` that the unawaited-plan position is owned by step 17 (`ATK-native-plan-build-inert`) / step 24 (`vibra-lower`) or add a tenth `workspaceRun` slice case that builds `readOnce(notes at true)` and returns without awaiting it.

---

### Independent derivation and field-by-field comparison table

#### Computed-field audit (`slice_fields.rs` vs step 06 guide)

Step 06's guide (`docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md:83-85`) defines exactly **three** computed kinds:

1. **`auditTrace.revision` (`workspace_revision`)**: recomputed in `slice_fields.rs:170-178,203-209,277` from each case's `tree/` directory (`capture` + `workspace_revision`); does not compare with itself. Independently verified here from raw SHA-256 over `docs/spec/05-tooling.md:659-725` (`stdlib` digest `sha256:b0a01b9ed7965e19c20623df7700a40bbbfc397bcd89afbb80d432f9e27df3f7`).
2. **Every `seed` (`StdlibIdentity::seed`)**: recomputed in `slice_fields.rs:128-140,217-235,279-286` from `stdlib/manifest.vibon` (`package.name = "std"`, `package.version = "0.0.2"`) and each record's `path` and implied kind (`@type` for `kind: @declared`, `@interface` for entity reference records); does not compare with itself. `DirReadText` is additionally recomputed from raw SHA-256 over `docs/spec/02-type-system.md:169-178` (`slice_fields.rs:319-328,396-443`). All 7 seeds were independently recomputed here from raw SHA-256 preimages.
3. **Every `policy` hash (`vibra_host::policy::hash`)**: recomputed in `slice_fields.rs:144-160,239-247,259-265,278` from each case's `tree/project.vibon` `@notes` recipe via `policy::decode_value` + `policy::hash`; does not compare with itself. Additionally recomputed from raw SHA-256 over `DIRECTORY_POLICY` (`docs/spec/03-effects.md:493-496`, `slice_fields.rs:58,400,410-443`).

Short abbreviations used in the table for readability (exact full digests verified in Commands 4 and 5):
- `SEED_ARGS` = `sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225` (`@std.env.EnvReadArgs`, `@interface`)
- `SEED_ENV_ERR` = `sha256:084f02af7bed4bd7416097401e712b15c2a20f8b881e306a6ca34fb7ce5b233a` (`@std.env.EnvError`, `@type`)
- `SEED_DIR_READ` = `sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1` (`@std.fs.DirReadText`, `@interface`)
- `SEED_REL_PATH` = `sha256:bbbe2bb2ef56a95ab0c02d2ae05ee06e2d32c6aed9156b63cfc8eca39071b734` (`@std.fs.RelativePath`, `@type`)
- `SEED_FS_ERR` = `sha256:3e8b6b5b4fbe27aed319b3a7f6a80a87a36fc79b644bc3c2f737c21e5f5bda41` (`@std.fs.FsError`, `@type`)
- `SEED_RESULT` = `sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761` (`@std.result.Result`, `@type`)
- `SEED_STR` = `sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a` (`@std.str.Str`, `@type`)
- `POL_HASH` = `sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f`
- `POL_DOC` = `{format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: ".txt"}}}`
- `DRV` = `{provider: @hostWorld.v2 version: "0.0.2"}`
- `ORIGIN_READ` = `{sourceId: "src/app/main.vib" start: 837u64 end: 869u64}`
- `GRANT_ARGS` = `{issuedBy: {kind: @binding leaf: @args} policy: "" rights: [{path: @std.env.EnvReadArgs seed: SEED_ARGS}] root: 1u64}`
- `GRANT_NOTES` = `{issuedBy: {kind: @binding leaf: @notes} policy: POL_HASH rights: [{path: @std.fs.DirReadText seed: SEED_DIR_READ}] root: 2u64}`
- `GRANT_NOTES_LIM` = `{issuedBy: {kind: @binding leaf: @notes} policy: POL_HASH rights: [{path: @std.fs.DirReadText seed: SEED_DIR_READ}] limits: {invocations: 2u64} root: 2u64}`
- `ARGS_READ` = `[{kind: @wrapper typeInfo: {kind: @declared path: @std.fs.RelativePath seed: SEED_REL_PATH arguments: []} value: {kind: @list values: ["a.txt"]}}]`
- `RES_ARGS(x)` = `{kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: SEED_RESULT arguments: [{kind: @list arguments: [{kind: @declared path: @std.str.Str seed: SEED_STR arguments: []}]} {kind: @declared path: @std.env.EnvError seed: SEED_ENV_ERR arguments: []}]} variant: @ok payload: {value: {kind: @list values: [x]}}}`
- `RES_READ_OK` = `{kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: SEED_RESULT arguments: [{kind: @declared path: @std.str.Str seed: SEED_STR arguments: []} {kind: @declared path: @std.fs.FsError seed: SEED_FS_ERR arguments: []}]} variant: @ok payload: {value: "hello"}}`
- `RES_READ_NOTFOUND` = `{kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: SEED_RESULT arguments: [{kind: @declared path: @std.str.Str seed: SEED_STR arguments: []} {kind: @declared path: @std.fs.FsError seed: SEED_FS_ERR arguments: []}]} variant: @err payload: {error: {kind: @enum typeInfo: {kind: @declared path: @std.fs.FsError seed: SEED_FS_ERR arguments: []} variant: @notFound}}}`

#### Unified field-by-field table (all 9 cases)

| Case | Field | Kind | Chapter sentence (`file:line`) | Derived value | File value | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `V2-RUNTIME-slice-reads-twice` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:487`, `07-diagnostics-and-conformance.md:574` | `"accepted"` | `"accepted"` | match |
| `V2-RUNTIME-slice-reads-twice` | `format` | hand-derived | `07-diagnostics-and-conformance.md:914` | `@targetRun.v2` | `@targetRun.v2` | match |
| `V2-RUNTIME-slice-reads-twice` | `result` | hand-derived | `05-tooling.md:487`, `06-runtime.md:1756`, `07-diagnostics-and-conformance.md:915` | `@command.ok` | `@command.ok` | match |
| `V2-RUNTIME-slice-reads-twice` | `applicationCode` | hand-derived | `06-runtime.md:1756`, `07-diagnostics-and-conformance.md:916` | `0u8` | `0u8` | match |
| `V2-RUNTIME-slice-reads-twice` | `stdout` | hand-derived | `06-runtime.md:850`, `07-diagnostics-and-conformance.md:917` | `{kind: @bytes values: []}` | `{kind: @bytes values: []}` | match |
| `V2-RUNTIME-slice-reads-twice` | `stderr` | hand-derived | `06-runtime.md:850`, `07-diagnostics-and-conformance.md:918` | `{kind: @bytes values: []}` | `{kind: @bytes values: []}` | match |
| `V2-RUNTIME-slice-reads-twice` | `startup` | hand-derived | `04-programs-and-packages.md:536-558`, `06-runtime.md:1725-1731`, `07-diagnostics-and-conformance.md:919,923-927` | `[{binding: @args status: @released} {binding: @notes status: @released}]` | `[{binding: @args status: @released} {binding: @notes status: @released}]` | match |
| `V2-RUNTIME-slice-reads-twice` | `trap` | hand-derived | `07-diagnostics-and-conformance.md:585,920` | absent | absent | match |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.format` | hand-derived | `06-runtime.md:1482` | `@auditTrace.v2` | `@auditTrace.v2` | match |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.target` | hand-derived | `06-runtime.md:1484` | `@app` | `@app` | match |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.drivers` | hand-derived | `05-tooling.md:707,720-721`, `06-runtime.md:1485`, `07-diagnostics-and-conformance.md:945` | `[DRV]` | `[DRV]` | match |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496`, `06-runtime.md:1486` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes from `project.vibon` + `sha2`) |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.policies[0].value` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1486` | `POL_DOC` | `POL_DOC` | match |
| `V2-RUNTIME-slice-reads-twice` | `auditTrace.redaction` | hand-derived | `06-runtime.md:1487` | `@none` | `@none` | match |
| `V2-RUNTIME-slice-reads-twice` | `events[0]` (`@startup` `@args`: `kind`, `binding`, `provider`, `status`, `grant.issuedBy/policy/rights[0].path/root`, no `limits`/`failure`) | hand-derived | `04-programs-and-packages.md:536-558`, `06-runtime.md:1503-1508,1553-1575` | `kind: @startup`, `binding: @args`, `provider: @host.env.args`, `status: @acquired`, `grant: GRANT_ARGS` | identical | match |
| `V2-RUNTIME-slice-reads-twice` | `events[0].grant.rights[0].seed` | computed (`StdlibIdentity::seed`) | `02-type-system.md:169-178` | `SEED_ARGS` | `SEED_ARGS` | match (`slice_fields.rs` recomputes from `stdlib/manifest.vibon`) |
| `V2-RUNTIME-slice-reads-twice` | `events[1]` (`@host` startup `env.readArgs`: `kind`, `invocation`, no `parent`, `phase`, `op`, `driver`, no `origin`, `grant`, `args`, `result` shape/variant/payload) | hand-derived | `04-programs-and-packages.md:504-508`, `06-runtime.md:704-715,842,852,855,990,1515-1536,1538-1549` | `kind: @host`, `invocation: 1u64`, `parent` absent, `phase: @startup`, `op: "env.readArgs"`, `driver: DRV`, `origin` absent, `grant: GRANT_ARGS`, `args: []`, `result: RES_ARGS("/notes")` | identical | match |
| `V2-RUNTIME-slice-reads-twice` | `events[1]` seeds (`EnvReadArgs`, `Result`, `Str`, `EnvError`) | computed (`StdlibIdentity::seed`) | `02-type-system.md:169-178` | `SEED_ARGS`, `SEED_RESULT`, `SEED_STR`, `SEED_ENV_ERR` | identical | match (`slice_fields.rs` recomputes) |
| `V2-RUNTIME-slice-reads-twice` | `events[2]` (`@startup` `@notes`: `kind`, `binding`, `provider`, `status`, `grant.issuedBy/rights[0].path/root`, no `limits`/`failure`) | hand-derived | `04-programs-and-packages.md:536-558`, `06-runtime.md:1503-1508,1553-1575` | `kind: @startup`, `binding: @notes`, `provider: @host.fs.directory`, `status: @acquired`, `grant: GRANT_NOTES` | identical | match |
| `V2-RUNTIME-slice-reads-twice` | `events[2].grant.policy` & `rights[0].seed` | computed (`policy::hash`, `StdlibIdentity::seed`, `sha2`) | `02-type-system.md:169-178`, `03-effects.md:493-496` | `POL_HASH`, `SEED_DIR_READ` | `POL_HASH`, `SEED_DIR_READ` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-reads-twice` | `events[3]` (`@host` read #1: `kind`, `invocation`, `parent`, `phase`, `op`, `driver`, `origin`, `grant`, `args`, `result` shape/variant/payload) | hand-derived | `04-programs-and-packages.md:316`, `06-runtime.md:175-180,842,852,855-856,985,1515-1549` | `kind: @host`, `invocation: 4u64`, `parent: 3u64`, `phase: @entry`, `op: "fs.readText"`, `driver: DRV`, `origin: ORIGIN_READ`, `grant: GRANT_NOTES`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match |
| `V2-RUNTIME-slice-reads-twice` | `events[3]` policy & seeds (`DirReadText`, `RelativePath`, `Result`, `Str`, `FsError`) | computed (`policy::hash`, `StdlibIdentity::seed`, `sha2`) | `02-type-system.md:169-178`, `03-effects.md:493-496` | `POL_HASH`, `SEED_DIR_READ`, `SEED_REL_PATH`, `SEED_RESULT`, `SEED_STR`, `SEED_FS_ERR` | identical | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-reads-twice` | `events[4]` (`@host` read #2: `kind`, `invocation`, `parent`, `phase`, `op`, `driver`, `origin`, `grant`, `args`, `result` shape/variant/payload) | hand-derived | `06-runtime.md:175-180,1515-1549` | `kind: @host`, `invocation: 6u64`, `parent: 5u64`, `phase: @entry`, `op: "fs.readText"`, `driver: DRV`, `origin: ORIGIN_READ`, `grant: GRANT_NOTES`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match |
| `V2-RUNTIME-slice-reads-twice` | `events[4]` policy & seeds | computed (`policy::hash`, `StdlibIdentity::seed`, `sha2`) | `02-type-system.md:169-178`, `03-effects.md:493-496` | `POL_HASH`, `SEED_DIR_READ`, `SEED_REL_PATH`, `SEED_RESULT`, `SEED_STR`, `SEED_FS_ERR` | identical | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-tail-await` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:487`, `07-diagnostics-and-conformance.md:574` | `"accepted"` | `"accepted"` | match |
| `V2-RUNTIME-slice-tail-await` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `04-programs-and-packages.md:536-558`, `05-tooling.md:487`, `06-runtime.md:850,1725-1756`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.ok`, `0u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-tail-await` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-tail-await` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:8ced62bd79e47a9b7a77266b3503cfe69013b4e33d962eda17fd1ff9e6101e17` | `sha256:8ced62bd79e47a9b7a77266b3503cfe69013b4e33d962eda17fd1ff9e6101e17` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-tail-await` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-tail-await` | `events[0..=2]` (startup `@args`, `env.readArgs` inv `1`, startup `@notes`) | hand-derived (+ computed seeds/policy) | `04-programs-and-packages.md:504-558`, `06-runtime.md:1503-1575` | same as `reads-twice` `events[0..=2]` | identical | match |
| `V2-RUNTIME-slice-tail-await` | `events[3]` (`@host` read #1 inside `readBoth` inv `3` -> `readOnce` inv `4`) | hand-derived (+ computed seeds/policy) | `06-runtime.md:1515-1549` | `invocation: 5u64`, `parent: 4u64`, `phase: @entry`, `op: "fs.readText"`, `driver: DRV`, `origin: ORIGIN_READ`, `grant: GRANT_NOTES`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match |
| `V2-RUNTIME-slice-tail-await` | `events[4]` (`@host` read #2 after `return await plan` -> `readOnce` inv `6`) | hand-derived (+ computed seeds/policy) | `06-runtime.md:242,1515-1549` | `invocation: 7u64`, `parent: 6u64`, `phase: @entry`, `op: "fs.readText"`, `driver: DRV`, `origin: ORIGIN_READ`, `grant: GRANT_NOTES`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match (value exact; see `N-03` on tail-await parent observability) |
| `V2-RUNTIME-slice-guard-refuses` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:494`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-guard-refuses` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `02-type-system.md:1379-1381`, `05-tooling.md:494,518`, `06-runtime.md:121-125,850,1757-1760`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.programFailed`, `7u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-guard-refuses` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-guard-refuses` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:e28eda182b55749ec126cef224d74df4fc5158b0f533673cc7e129824a2c46ee` | `sha256:e28eda182b55749ec126cef224d74df4fc5158b0f533673cc7e129824a2c46ee` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-guard-refuses` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-guard-refuses` | `events[0..=2]` (startup `@args`, `env.readArgs` inv `1`, startup `@notes`; no `@entry` event) | hand-derived (+ computed seeds/policy) | `02-type-system.md:1379-1381`, `06-runtime.md:121-125,1503-1575` | same as `reads-twice` `events[0..=2]`; 3 events total (no `fs.readText`) | identical (3 events) | match |
| `V2-RUNTIME-slice-exit-guard-replaces` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:494`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-exit-guard-replaces` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `02-type-system.md:1383-1389`, `05-tooling.md:494,518`, `06-runtime.md:127-135,850,1757-1760`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.programFailed`, `9u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-exit-guard-replaces` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-exit-guard-replaces` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:967dfbce7610f1f79f2ca9df3c8fb9175af3c5d2df4d9a4e2ba944186b191f56` | `sha256:967dfbce7610f1f79f2ca9df3c8fb9175af3c5d2df4d9a4e2ba944186b191f56` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-exit-guard-replaces` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-exit-guard-replaces` | `events[0..=4]` (3 startup events + 2 `fs.readText` reads at `inv 4/parent 3` and `inv 6/parent 5`) | hand-derived (+ computed seeds/policy) | `02-type-system.md:1383-1389`, `06-runtime.md:127-135,1503-1575` | identical to `reads-twice` `events[0..=4]` | identical | match |
| `V2-RUNTIME-slice-file-missing` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:494`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-file-missing` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `05-tooling.md:494,518`, `06-runtime.md:850,1135,1433,1757-1760`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.programFailed`, `3u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-file-missing` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-file-missing` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-file-missing` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-file-missing` | `events[0..=2]` (startup `@args`, `env.readArgs` inv `1`, startup `@notes`) | hand-derived (+ computed seeds/policy) | `04-programs-and-packages.md:504-558`, `06-runtime.md:1503-1575` | same as `reads-twice` `events[0..=2]` | identical | match |
| `V2-RUNTIME-slice-file-missing` | `events[3]` (`@host` read #1 returning `FsError.notFound()`; 4 events total) | hand-derived | `06-runtime.md:855,985,1135,1281,1433,1515-1549,1660-1663` | `kind: @host`, `invocation: 4u64`, `parent: 3u64`, `phase: @entry`, `op: "fs.readText"`, `driver: DRV`, `origin: ORIGIN_READ`, `grant: GRANT_NOTES`, `args: ARGS_READ`, `result: RES_READ_NOTFOUND` | identical (4 events total) | match |
| `V2-RUNTIME-slice-file-missing` | `events[3]` policy & seeds (`DirReadText`, `RelativePath`, `Result`, `Str`, `FsError` x2) | computed (`policy::hash`, `StdlibIdentity::seed`, `sha2`) | `02-type-system.md:169-178`, `03-effects.md:493-496` | `POL_HASH`, `SEED_DIR_READ`, `SEED_REL_PATH`, `SEED_RESULT`, `SEED_STR`, `SEED_FS_ERR` | identical | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-invalid-path` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:494`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-invalid-path` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `03-effects.md:527-533,542`, `05-tooling.md:494,518`, `06-runtime.md:140-146,367-370,850,1757-1760`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.programFailed`, `2u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-invalid-path` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-invalid-path` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:8e11ae6384d62aa4bb505d0a303d1ded3d1fee9450a5f6f38da184bfb84a2225` | `sha256:8e11ae6384d62aa4bb505d0a303d1ded3d1fee9450a5f6f38da184bfb84a2225` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-invalid-path` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-invalid-path` | `events[0..=2]` (startup `@args`, `env.readArgs` inv `1`, startup `@notes`; no `@entry` event) | hand-derived (+ computed seeds/policy) | `03-effects.md:527-533,542`, `06-runtime.md:367-370,1503-1575` | same as `reads-twice` `events[0..=2]`; 3 events total (no `fs.readText`) | identical (3 events) | match |
| `V2-RUNTIME-slice-required-refused` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:491`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-required-refused` | `case.toml: expect.diagnostics[0]` | hand-derived | `04-programs-and-packages.md:553,559-560,566-567`, `07-diagnostics-and-conformance.md:123,370` | `code = "@grant.requiredUnavailable"`, `level = "@error"`, `source = "project.vibon"`, `span = {start = 283, end = 561}` | identical | match |
| `V2-RUNTIME-slice-required-refused` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `trap` | hand-derived | `05-tooling.md:491,520`, `06-runtime.md:850,1718-1719`, `07-diagnostics-and-conformance.md:585,914-920` | `@targetRun.v2`, `@command.operationalFailure`, absent, empty bytes, empty bytes, absent | identical | match |
| `V2-RUNTIME-slice-required-refused` | `startup` | hand-derived | `04-programs-and-packages.md:553,559-560`, `06-runtime.md:1725-1731`, `07-diagnostics-and-conformance.md:919,923-927` | `[{binding: @args status: @released} {binding: @notes status: @refused failure: @grant.requiredUnavailable}]` | identical | match |
| `V2-RUNTIME-slice-required-refused` | `auditTrace.format`, `target`, `drivers`, `policies`, `redaction` | hand-derived | `04-programs-and-packages.md:176`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `[:]` (no grant projection refers to `@notes`'s policy), `@none` | identical | match |
| `V2-RUNTIME-slice-required-refused` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | `sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-required-refused` | `events[0]` (`@startup` `@args`) | hand-derived (+ computed `SEED_ARGS`) | `04-programs-and-packages.md:536-558`, `06-runtime.md:1503-1575` | `kind: @startup`, `binding: @args`, `provider: @host.env.args`, `status: @acquired`, `grant: GRANT_ARGS` | identical | match |
| `V2-RUNTIME-slice-required-refused` | `events[1]` (`@host` startup `env.readArgs` returning `["/missing"]`) | hand-derived (+ computed seeds) | `04-programs-and-packages.md:504-508`, `06-runtime.md:990,1515-1549` | `kind: @host`, `invocation: 1u64`, `parent` absent, `phase: @startup`, `op: "env.readArgs"`, `driver: DRV`, `origin` absent, `grant: GRANT_ARGS`, `args: []`, `result: RES_ARGS("/missing")` | identical | match |
| `V2-RUNTIME-slice-required-refused` | `events[2]` (`@startup` `@notes` refused required leaf; 3 events total) | hand-derived (`failure.message` outside contract) | `04-programs-and-packages.md:553,559-560`, `06-runtime.md:1464,1503-1508`, `07-diagnostics-and-conformance.md:1141-1142` | `kind: @startup`, `binding: @notes`, `provider: @host.fs.directory`, `status: @refused`, `grant` absent, `failure: {code: @grant.requiredUnavailable message: <human text>}` | `failure: {code: @grant.requiredUnavailable message: "the world holds no directory /missing"}` (3 events total) | match (`message` non-normative & projected away) |
| `V2-RUNTIME-slice-optional-absent` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:494`, `07-diagnostics-and-conformance.md:574,1132` | `"unknown"` | `"unknown"` | match |
| `V2-RUNTIME-slice-optional-absent` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `trap` | hand-derived | `04-programs-and-packages.md:558-559`, `05-tooling.md:494,518`, `06-runtime.md:850,1720,1757-1760`, `07-diagnostics-and-conformance.md:585,914-920` | `@targetRun.v2`, `@command.programFailed`, `4u8`, empty bytes, empty bytes, absent | identical | match |
| `V2-RUNTIME-slice-optional-absent` | `startup` | hand-derived | `04-programs-and-packages.md:553,558-559`, `07-diagnostics-and-conformance.md:919,923-927` | `[{binding: @args status: @released} {binding: @notes status: @refused}]` (no `failure` because leaf did not stop startup) | identical | match |
| `V2-RUNTIME-slice-optional-absent` | `auditTrace.format`, `target`, `drivers`, `policies`, `redaction` | hand-derived | `04-programs-and-packages.md:176`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `[:]`, `@none` | identical | match |
| `V2-RUNTIME-slice-optional-absent` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:2a1663d04bb240898eed18960ea09ef82624b634368637a42987e74cc2788dbc` | `sha256:2a1663d04bb240898eed18960ea09ef82624b634368637a42987e74cc2788dbc` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-optional-absent` | `events[0..=1]` (startup `@args`, `env.readArgs` inv `1` returning `["/missing"]`) | hand-derived (+ computed seeds) | `04-programs-and-packages.md:504-558`, `06-runtime.md:1503-1575` | same as `required-refused` `events[0..=1]` | identical | match |
| `V2-RUNTIME-slice-optional-absent` | `events[2]` (`@startup` `@notes` refused optional leaf; 3 events total) | hand-derived | `04-programs-and-packages.md:553,558-559`, `06-runtime.md:1503-1508,1720` | `kind: @startup`, `binding: @notes`, `provider: @host.fs.directory`, `status: @refused`, `grant` absent, `failure` absent | identical (3 events total) | match |
| `V2-RUNTIME-slice-limit-exact` | `case.toml: expect.verdict` | hand-derived | `05-tooling.md:487`, `07-diagnostics-and-conformance.md:574` | `"accepted"` | `"accepted"` | match |
| `V2-RUNTIME-slice-limit-exact` | `format`, `result`, `applicationCode`, `stdout`, `stderr`, `startup`, `trap` | hand-derived | `03-effects.md:629-646`, `05-tooling.md:487`, `06-runtime.md:850,1756`, `07-diagnostics-and-conformance.md:914-927` | `@targetRun.v2`, `@command.ok`, `0u8`, empty bytes, empty bytes, `[@args @released, @notes @released]`, absent | identical | match |
| `V2-RUNTIME-slice-limit-exact` | `auditTrace.format`, `target`, `drivers`, `policies[0].value`, `redaction` | hand-derived | `03-effects.md:469-496`, `06-runtime.md:1482-1487` | `@auditTrace.v2`, `@app`, `[DRV]`, `POL_DOC`, `@none` | identical | match |
| `V2-RUNTIME-slice-limit-exact` | `auditTrace.revision` | computed (`workspace_revision`) | `05-tooling.md:659-725`, `06-runtime.md:1483` | `sha256:dd22488b6df31d93d3729376ecbde1e4392e923bf9b889b189b70e7efb8015d2` | `sha256:dd22488b6df31d93d3729376ecbde1e4392e923bf9b889b189b70e7efb8015d2` | match (`slice_fields.rs` recomputes from `tree/`) |
| `V2-RUNTIME-slice-limit-exact` | `auditTrace.policies[0].key` | computed (`policy::hash` + `sha2`) | `03-effects.md:493-496` | `POL_HASH` | `POL_HASH` | match (`slice_fields.rs` recomputes + `sha2`) |
| `V2-RUNTIME-slice-limit-exact` | `events[0..=1]` (startup `@args`, `env.readArgs` inv `1`) | hand-derived (+ computed seeds) | `04-programs-and-packages.md:504-558`, `06-runtime.md:1503-1575` | same as `reads-twice` `events[0..=1]` | identical | match |
| `V2-RUNTIME-slice-limit-exact` | `events[2]` (`@startup` `@notes` with `limits: {invocations: 2u64}`) | hand-derived (+ computed `POL_HASH`, `SEED_DIR_READ`) | `04-programs-and-packages.md:472-476`, `06-runtime.md:1503-1508,1553-1561` | `kind: @startup`, `binding: @notes`, `provider: @host.fs.directory`, `status: @acquired`, `grant: GRANT_NOTES_LIM` | identical | match |
| `V2-RUNTIME-slice-limit-exact` | `events[3]` (`@host` read #1, `inv 4/parent 3`, `grant.limits` unchanged at `2u64`) | hand-derived (+ computed policy & seeds) | `03-effects.md:629-646`, `06-runtime.md:1515-1561` ("never a remaining amount") | `invocation: 4u64`, `parent: 3u64`, `grant: GRANT_NOTES_LIM`, `origin: ORIGIN_READ`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match |
| `V2-RUNTIME-slice-limit-exact` | `events[4]` (`@host` read #2, `inv 6/parent 5`, `grant.limits` unchanged at `2u64`) | hand-derived (+ computed policy & seeds) | `03-effects.md:629-646`, `06-runtime.md:1515-1561` ("never a remaining amount") | `invocation: 6u64`, `parent: 5u64`, `grant: GRANT_NOTES_LIM`, `origin: ORIGIN_READ`, `args: ARGS_READ`, `result: RES_READ_OK` | identical | match |

---

### Verdicts on Notes 1 to 7 under "Step 06 (slice-fixture)" in `gate1-notes.md`

1. **Note 1 (`V2-RUNTIME-slice-guard-refuses` — "`wanted` false at both awaits"):** **Confirmed (minor guide wording mismatch; see `N-05`).** In `V2-RUNTIME-slice-guard-refuses/tree/src/app/main.vib:52-57`, `first` receives `ExitCode(7u8)`, `passed(first)` returns `Option.none()`, and `main` returns `ExitCode(7u8)` at line 55 without reaching the second `await`. Every observable in `target-run.vibon` conforms to `02-type-system.md:1379-1381` and `06-runtime.md:121-125`; only the phrase `"at both awaits"` in `06-slice-fixture.md:139` is inaccurate.
2. **Note 2 (`V2-RUNTIME-slice-file-missing` — "the typed error reaches `main`"):** **Confirmed (minor guide wording mismatch; see `N-05`).** In `V2-RUNTIME-slice-file-missing/tree/src/app/main.vib:40-43`, `readOnce` matches `Result.ok` and converts `Result.err(error: FsError.notFound())` into `ExitCode(3u8)`, matching Q11 (`spec-questions.md:540-550`). The typed error `FsError.notFound()` is observed in `events[3].result`, and `ExitCode(3u8)` reaches `main` and becomes `applicationCode: 3u8`. Only the wording in `06-slice-fixture.md:141` is imprecise.
3. **Note 3 (unawaited plan position — "`V2-RUNTIME-plan-built-not-run`"):** **Confirmed, and `V2-RUNTIME-plan-built-not-run` does not fill the M4 gap (see `N-05`).** None of the nine slice cases builds a plan and leaves it unawaited. Inspecting `conformance/cases/RUNTIME/V2-RUNTIME-plan-built-not-run/case.toml:4` and `tree/src/app/main.vib:1-7` shows it is a `workspaceTest` case (`pending v0.0.3-m1`, not run on the stepper or Windows native executable in M4) whose `proc spin` performs no host operation at all. On native code, `ATK-native-plan-build-inert` [17] tests `Inst::Plan`, not `vibra-lower`, so `06-slice-fixture.md:128` has no three-executor or lowering case.
4. **Note 4 (extra callables `isCode`, `passed`, `readBoth`, guards calling `fn`s, guards on `fn`s):** **Partially covered, with one major uncovered IR form (`N-02`).** Calling a source `fn` inside a guard predicate (`isCode`) and placing `requires … else` / `ensures … else` on a `fn` (`passed`, `finished`) ARE covered by `architecture.md:71,77` and explicitly tested by `steps/19-lower-guards.md:71` (only Risk 11 at `architecture.md:611` understates them). **However**, checking `crates/vibra-types/src/check/expr.rs:5023,5233-5244` reveals that irrefutable destructuring `let` statements — both `let ExitCode(value) be code endlet` (in `isCode`, all 9 cases) and `let Result.ok(value: at) be RelativePath(["a.txt"]) endlet` (in `main`, 8 cases) — lower to one-arm **`Expr::Match`** in checked IR. `architecture.md:64-80` omits `Expr::Match`, and `steps/11-lower-core.md:83` (`ATK-native-refused-before-lowering`) expects `Expr::Match` to be refused, which would reject all nine slice cases in step 11.
5. **Note 5 (`V2-RUNTIME-slice-optional-absent` — code 4 / `@command.programFailed`, row marked "positive"):** **No defect.** Per `04-programs-and-packages.md:558-559`, a refused optional leaf is bound to `Option.none()` and startup succeeds (the positive side of startup order, contrasting with `required-refused`). Returning `ExitCode(4u8)` distinguishes the `Option.none()` branch from the normal `0u8` path and correctly yields `result: @command.programFailed`, `applicationCode: 4u8`, and `verdict = "unknown"` (`05-tooling.md:494`, `06-runtime.md:1760`, `07-diagnostics-and-conformance.md:1132` / Q23).
6. **Note 6 (`let … else` on an irrefutable constant-construction pattern):** **Confirmed — the checker IS wrong (`N-01`, `blocker`).** By `02-type-system.md:1406-1409`, `Result.ok(value: _)` over `RelativePath(["a.txt"])` is irrefutable because rule 1 (`GUARD-1`) proves the construction succeeds; by `01-source-language.md:783-786`, `02-type-system.md:1158-1159`, and `07-diagnostics-and-conformance.md:318`, an irrefutable pattern with `else` MUST be rejected with `@pattern.irrefutableLetElse`. In `crates/vibra-types/src/check/expr.rs:4981-4998`, the `fallback` branch checks only structural coverage and skips `construction_pattern`, so `vibra check` accepts the 3-line program in `N-01` with `@command.ok` and no diagnostics. (The nine slice cases do not rely on this bug: the 8 valid-path cases omit `else`, and `invalid-path` constructs `RelativePath([".."])`, which fails rule 1.)
7. **Note 7 (provenance of the nine expectations):** **Confirmed clean on the expectations themselves.** Every hand-derived field and every computed field across all nine `target-run.vibon` files and `case.toml` files was derived here independently from `docs/spec/01`–`07` (and raw SHA-256 preimages) before opening any expected file, and every value matches 100% with zero discrepancies. `slice_fields.rs` recomputes all three computed kinds from the case inputs and verifies `DirReadText` and `@notes`'s policy hash a second time with `sha2` alone.

## Reviewer F

- Model: Claude Fable 5.2 (`claude-fable-5-2`).
- Commit read: `0594e2c45cc4200e3296914406e10b3645ddea8d` (branch `m4/09-review-rebase`).
- Step commits: 03 is `de795344`, 08 is `0594e2c4`. No later commit touches a file of step 03.
- `git status --short` is empty at the end. I changed no tracked file. My one probe was an untracked `crates/vibra-workspace/examples/probe_f.rs`, deleted after its runs.

### Commands and exit codes

| Command | Exit | Result |
| --- | --- | --- |
| `git rev-parse HEAD`, `git status --short`, `git log --oneline -14` | 0 | the commit above, clean |
| `git show --stat de795344`, `git show --stat 0594e2c4`, `git show de795344 -- <files>`, `git show 'de795344^:crates/vibra-workspace/src/run.rs'` | 0 | the diff of each step and `run.rs` before the move |
| `cargo test --locked --offline -p vibra-host --all-features --test it launch` | 0 | 4 passed |
| `cargo test --locked --offline -p vibra-workspace --all-features -- build_identity run:: dual_run slice_fields` | 0 | 7 unit and 40 integration tests passed |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1745 passed, 0 failed, 0 unknown, 0 unavailable; `interpreter: 360 matched, 0 pending, 0 failed` |
| `cargo run --locked --offline -p vibra-workspace --example probe_f -- <scratch> <fixture tree>` (twice) | 0 | the probe lines quoted under F-03, F-04, F-06 |

Not run: clippy, fmt, doc, and the whole test suites of the three crates. I ran the rows of the two steps only.

One thing outside my scope: the step table marks step 07 `planned`, there is no `M4 step 07` commit, and the five `-v1` crates are still in `crates/`. Step 09 depends on 07.

### Summary

Nothing here is a blocker. The move of step 03 preserves `vibra run`, and step 08 follows chapter 04 where the guide did not. Four findings are major, because a later step builds on each:

- **F-01**: a caller can start, enter, and release outside the sequence; only a narrow text scan objects.
- **F-02**: the diagnostic of a shared ending is private to `vibra-workspace`, and step 23 needs it in the bridge.
- **F-05**: the recorded symbols leave out an operation the executable performs at startup; Q22 never ruled on startup reads.
- **F-06**: which sources a build lists is decided by a second import walk in the identity, with no chapter sentence.

F-05 and F-06 change a published preimage, so they need a ruling before step 26 records the fields.

### Brief item 1: the four questions

#### Does `vibra run` behave byte for byte as before the move?

Yes, by reading the two versions side by side, with two fields less well pinned than the rest (F-04). Every observable that could differ:

| Observable | Before (`de795344^`, `run.rs`) | After | Pinned by |
| --- | --- | --- | --- |
| the `@targetRun.v2` text | `RunOutcome::document`, lines 193 to 243 | `launch::document`, `launch.rs:226-276`, the same statements over `Observation` | the 29 `workspaceRun` cases of the corpus (all pass); `each_present_ending_keeps_its_document`, `run.rs:1171` |
| result, code, trap | the `match` of `outcome`, lines 683 to 801 | `launch::observed`, `launch.rs:157-203`, no wildcard | the same test, one row per ending |
| the ending's diagnostic | built in the same `match` | `PreparedTarget::diagnostic`, `run.rs:732-791`, then `Interpreter::complete`, `run.rs:512-519` | the same test compares whole `Diagnostic` values |
| `limitsReached` | pushed in the `match` | `run.rs:760` | the same test; `atk_release_on_exhaustion` |
| the trace of a refused admission | `empty_trace(revision, target)` | `AuditTrace::new(header)`, `launch.rs:75`; equal field for field (`trace.rs:582-591`) | `refused_admission_starts_nothing`, `tests/it/launch.rs:302` |
| startup record, release order, log | `startup::release` once | once, `launch.rs:96`; `release` reads neither `bindings` nor `fault`, so the two `take()` calls change nothing (`startup.rs:866-885`) | `atk_launch_sequence_single`, `a_failed_release_leaves_the_result_and_one_log_line`, `atk_release_on_trap` |
| streams read after release | `output(driver)` after release | `run.rs:624-625`, after `launch` returns | `v2_runtime_run_trap`, `a_finished_run_releases_too` |
| `programResult` | `execution.canonical` | recomputed, `run.rs:718-730` | only `is_some()` and `is_string()`: F-04 |
| endings before a launch | `before_startup`, `defect` | unchanged text, `run.rs:226-273` | `V2-RUNTIME-run-static-error`, `V2-RUNTIME-run-target-selection`, `v2_runtime_run_target_selection` |

The step's commit changes no file under `conformance/` and none of `vibra-cli`. I could not compare the corpus counts with the commit before the step, since the builder's report is not on disk; at this commit every case passes.

#### Can a caller start or release outside the sequence?

Yes. See F-01. What the types do give: `release` takes `Started` by value, so one startup is released at most once, and dropping a `Started` releases (`startup.rs:440-447`), so at least once. That a startup happens only inside `launch` is a convention.

#### Is any `@targetRun.v2` document written outside the one writer?

No. The format text is produced at `launch.rs:228` and nowhere else in non-test source: a search of `crates/**/*.rs` for `targetRun` and `TARGET_RUN_FORMAT` finds, outside comments and tests, only `launch.rs:106`, `launch.rs:228`, and the re-export at `run.rs:47`. Every ending before a launch goes through `RunOutcome::document`, which is one call of `launch::document` (`run.rs:142-152`). The scan that guards this is weaker than it looks: F-09.

#### Does the build identity read anything outside the snapshot?

No. `build.rs` names no file system, environment, clock, `cfg`, or path API. Its inputs are the snapshot's revision records and units, the plan, the ceiling, and the checked program, which must come from the same snapshot (the revision is recomputed and compared, `build.rs:210-215`). Two toolchain constants take part, `HOST_REGISTRY_MAJOR` and the `since` of a registry row. It does parse source text that the snapshot holds (`build.rs:153`): F-06.

### Brief item 2: step 08 against chapter 04, field by field

| Field | Chapter 04 sentence | What the code writes | Must move: does it? | Must not move: does it hold? |
| --- | --- | --- | --- | --- |
| `toolchain` | "the exact toolchain" | the bytes of the snapshot's one `toolchain` record, which are the canonical `@toolchain.v2` text (`revision.rs:145-152`, `build.rs:216-220`) | not testable: the record is embedded and `build_identity` takes no other | yes |
| `revision` | "the workspace revision the build was taken from" | `workspace_revision` of the snapshot's records | yes, any captured byte | the checkout's path: `atk_build_identity_path_independent` |
| `target` | "the target's name" | `plan.target` | yes: `sources_follow_…` builds two targets | yes |
| `sources` | "every source the target and its dependencies contributed; `digest` is `sha256:` and the SHA-256 of the exact bytes" | an import closure the identity computes itself | a source byte: yes | **F-06**: the sentence does not fix the list |
| `dependencies` | "every dependency, with its content hash"; the Q24 sentence | every dependency unit; project file plus the library's modules, at dependency-relative paths (`build.rs:97-128`) | a dependency's byte: `q24_each_library_hashes_its_captured_tree_only` | an uncaptured file under it: same test. `@git`: F-07 |
| `effects` | "the target's admission ceiling, sorted by `path`" | `ceiling.roots()`, sorted by path (`types.rs:243-250`) | a changed ceiling: `ceiling_and_grants_use_schema_order_…` | the entry's own row widened inside the ceiling changes only `sources` and `revision`: `atk_build_identity_moves_with_source` |
| `grants` | "the target's `grants` dict, as validated" | `recipe_bytes` per leaf, policy normalized, in dict order | a recipe: yes | field order as written: yes. Key order as written: yes, my probe wrote `@notes` before `@args` and the record has `@args` first |
| `registry` | "the host registry version the executable requires and the wire symbols it binds"; 06: "the greatest `since` among them, or zero for none" | major 2; the greatest `since`; the reachable symbols, sorted | an operation made reachable: yes | an unreachable body: yes. A startup read: **F-05** |
| no `triple` | Q3: "It depends on no emitted byte and on no target." | no such input exists | n/a | yes: `build_directories_outputs_and_triples_are_outside_the_preimage` |
| the hash | "`vibraSemanticIdentityV2`, a zero byte, and the canonical bytes" | `build.rs:291-294` | n/a | n/a |

The record is on one line with single spaces and no trailing newline, as "Canonical serialization" requires. The Q24 walk to the nearest project file is right: a target root is "a non-empty relative path without `.` or `..` parts" and may not lie beneath another project file, so the nearest marker above a library root is its own package's.

`reachable_symbols` against the chapter and Q22: it follows `reads`, `calls`, and `values` of the flow facts from the entry (`build.rs:49-92`). `calls` already holds "every implementation and default a contract call may select" (`module_set.rs:186-189`), and a callable created as a value is followed whether or not it is called, so the set is the conservative one Q22 describes. I found no reachable body it misses. It is a second copy of the lowering's walk: F-08.

### Findings

#### F-01, major: starting and releasing outside the sequence is stopped by a convention

- **Where.** `crates/vibra-host/src/startup.rs:283`, `:802`, `:866` (`pub fn admit`, `start`, `release`); `crates/vibra-host/tests/it/launch.rs:209-226` (the scan).
- **Breaks.** Architecture I16: "Startup order, statuses, and reverse release on every ending are those of `vibra run`", enforced by "`vibra_host::launch`, the one sequence", and failing "only if a caller starts or releases outside the sequence".
- **Shows it.** The call compiles from any crate that names `vibra-host`: `crates/vibra-host/tests/it/startup.rs:32-34` imports `admit, release, start` from outside the crate, and `run.rs` before the move called them (lines 574 to 590). `Entry::enter` can also be called on a `broker::Context` with no startup at all, as `run.rs:1244-1250` does. The scan reads only `crates/vibra-workspace/src` and looks for the two texts `startup::start(` and `startup::release(`. It does not see `use vibra_host::startup::{release, start};` followed by `start(admission, &mut context)`, and it does not read the bridge, where step 23 puts the launcher.
- **Today.** No such call exists: the only calls are `launch.rs:69`, `:81`, `:96`.
- **Fix.** Make `start`, `release`, and `Started` crate-private, opened to the crate's own integration tests behind the existing `testing` feature. Failing that, scan every crate's `src` except `vibra-host`, for the bare names as well as the paths.

#### F-02, major: the diagnostic of a shared ending is not part of the seam

- **Where.** `crates/vibra-workspace/src/run.rs:629-656` (`startup_failure`) and `:732-791` (`diagnostic`), both private.
- **Breaks.** Architecture decision 2, "One launch sequence and one observation writer", against step 23, task 1: "The process writes the diagnostic of the exit", "the code and the location the same refusal has under `vibra run`". The graph gives `vibra-nexus-bridge -> vibra-nexus, vibra-ir, vibra-host`, so the bridge cannot reach the mapping.
- **Shows it.** The code of each ending (`@tool.unavailable`, the refusal's code, `@runtime.memoryExhausted`, `@runtime.invalidHostValue`, `@grant.requiredUnavailable` or `@grant.acquisitionFailed`, the trap's) and its location are decided in `run.rs` only. Step 23 must write the same table again, and nothing binds the two.
- **Fix.** A function beside `observed` in `vibra_host::launch` that answers the code, the location, and the message of an `Ending<Infallible>` from the ending, the startup record, and the target's origin. `vibra-host` already depends on `vibra-diagnostics`. `PreparedTarget::diagnostic` and the launcher both call it. No signature of `launch`, `Launch`, `Ending`, or `run_with` changes.

#### F-03, minor: the interpreter's exact diagnostic is patched in by index, and one public path skips the patch

- **Where.** `crates/vibra-workspace/src/run.rs:512-519` (`complete`), `:595-605` (`interpret`), `:587-593` (`interpreter`, public).
- **Breaks.** Step 03, task 5: "`run_target` and `run_target_on` are `PreparedTarget::run_with` over the interpreter's `Entry`", and "`RunOutcome` is field for field what it was".
- **Shows it.** A recursive program under `MemoryBudget::new(1 << 20)`: `run_target` reports "the memory budget of 1048576 bytes is exhausted"; `prepared.run_with(&mut WorldDriver::new(&world), &mut prepared.interpreter(budget), …)` reports "the entry exhausted its memory". The two outcomes are unequal and the two documents are equal. For a conflicting fixture the code would differ too (`@test.conflictingFixture` against `@runtime.invalidHostValue`); that one is by reading `run.rs:549-558`, unverified by a run, since no target obtains a `TestWorld`.
- **Verdict on the index.** It is correct today: `diagnostic` is set only when the ending is `Entered`, and that ending always appends exactly one diagnostic at `target.diagnostics.len()`.
- **Fix.** Pass the detail to `outcome` as an argument and replace the shared diagnostic where it is made, and extend `prepared_target_names_the_project_span_and_runs_the_same_entry` (`tests/it/run.rs:203`) to an exhausted run. Do not bound `run_with` by a trait of `vibra-workspace`: `Run` of `vibra-nexus` could not implement it.

#### F-04, minor: the regression of the move leaves `programResult` and one row unpinned

- **Where.** `crates/vibra-workspace/src/run.rs:704`, `:718-730`, `:1171-1420`; `crates/vibra-workspace/tests/it/run.rs:230`; `crates/vibra-cli/tests/it/run_command.rs:175`.
- **Breaks.** Step 03's row "each present ending keeps its document": "one run per row of task 5's table".
- **Shows it.** `program_result` used to be `execution.canonical` and is now re-encoded from the code. The two are equal by reading: both are `value_document` of `Wrapper(U8(code))` at the entry's result type (`vibra-interp/src/encode.rs:663-671`, `evaluate.rs:163-175`, `vibra-ir/src/value.rs:570-572`). No test states the text; two say only that there is one. `each_present_ending_keeps_its_document` has no row for `Ending::StartupFailed`.
- **Fix.** Assert the text for a returning run (for `ExitCode(7u8)` my probe printed the `@value.v2` document with `value: 7u8`), and add the `StartupFailed` row with its `@grant.requiredUnavailable` diagnostic.

#### F-05, major, needs a ruling: the symbols leave out an operation the executable performs at startup

- **Where.** `crates/vibra-workspace/src/identity/build.rs:44-48`; `crates/vibra-workspace/tests/it/build_identity.rs:148-158`.
- **Breaks.** 06 Registry versioning: "A build records the exact symbols it requires and the derived registry minor: the greatest `since` among them, or zero for none." and "A runtime supports major M, minor N only if it implements every required row with the same meaning."
- **Shows it.** The fixture's expectation, `conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/target-run.vibon`, holds a host event of phase `@startup`, invocation 1, `op: "env.readArgs"`. The identity of the same target has `symbols: ["fs.readText"]`, and the test asserts that `env.readArgs` is absent. Step 08's row describes "a ceiling that names an operation no path performs", but the startup of this fixture performs it on every run. Q22 lists the ceiling, the reachable members, and the lowered program, and says nothing of startup reads.
- **Consequence.** A row used only by a startup read would not raise the derived minor, so admission would pass on a runtime that lacks it. Every row has `since: 0` today (`vibra-ir/src/external/host.rs:616`, `:762`), so no minor differs yet; the symbol list does.
- **Fix.** Rule it before step 26. Either the symbols are the reachable members and the operations of the plan's startup steps, with I27's three lists compared accordingly; or chapter 06 gains the sentence that a startup read is the runtime's and no symbol of the build. The row "no path performs" already has an honest case: `@std.io.StdoutText` in `ceiling_and_grants_use_schema_order_…`.

#### F-06, major, needs a ruling: which sources a build lists is decided by a second import walk

- **Where.** `crates/vibra-workspace/src/identity/build.rs:130-171`; `tests/it/build_identity.rs:343-372`.
- **Breaks.** 04 Build products: "every source the target and its dependencies contributed". Step 08, task 1: "the function reads the prepared target and nothing else", and task 2: "`sources` and `dependencies` come from the snapshot's revision records".
- **Shows it.** `source_ids` parses each module again and follows `use` locators by a prefix rule of its own. A sibling library contributes only the modules reached that way; a dependency contributes every module, imported or not. My probe, a binary `@other` that imports `@helper.result.value` beside an unimported `src/helper/unrelated.vib`:
  - `sources` lists `src/helper/result.vib` and `src/other/main.vib` only;
  - a name error in `unrelated.vib` stops the target's preparation, and so does one in `tests/`;
  - a type error in `unrelated.vib` does not.
  So the sentence admits at least three lists (the import closure, every module of each library named, every source of the snapshot), and the test pins one of them with no sentence.
- **Consequence.** The identity itself still moves with any byte, through `revision`. What is undecided is the content of a published field, which step 26 records.
- **Fix.** Rule what "contributed" means for a sibling library and for an unimported dependency, write the sentence into chapter 04, and take the list from what the check already holds instead of a parse inside the identity.

#### F-07, minor: the `@git` sentence has no code and nothing will notice

- **Where.** `crates/vibra-workspace/src/identity/build.rs:236-245`.
- **Breaks.** 04: "The content hash of a `@git` dependency is that of its vendored tree."
- **Shows it.** Every `UnitKind::Dependency` gets the local rule. It cannot be reached today: a `@git` entry is `@tool.unavailable` (`snapshot.rs:556-561`).
- **Fix.** Table it with the release that admits `@git`, or have `content_hash` refuse a dependency that is not `@path`, so the gap cannot pass in silence.

#### F-08, minor: reachability is walked twice

- **Where.** `crates/vibra-workspace/src/identity/build.rs:79-89`; `crates/vibra-lower/src/lib.rs:252-272`.
- **Breaks.** Step 08, task 2: "Invariant: reachability is one function, which step 26 compares with the lowered program's list." I27 names the risk: "reachability is computed by two different functions that agree on the fixture".
- **Shows it.** The lowering destructures `Facts` naming every field, so a new field stops its build. The identity reads three fields by name, so a new field passes unseen. The two agree today.
- **Fix.** One function in `vibra-ir`, beside `reaches_itself` (`program.rs:48`), that both call; at the least, destructure `Facts` exhaustively in `build.rs`.

#### F-09, minor: the scan for a second writer looks for two spellings

- **Where.** `crates/vibra-workspace/tests/it/run.rs:168-199`; `crates/vibra-host/src/launch.rs:106`.
- **Breaks.** I19: "Every `@targetRun.v2` document … is written by one writer".
- **Shows it.** A writer spelt `format!("format: {}", TARGET_RUN_FORMAT)` or built with `push_str` passes the scan, and the constant is public and re-exported (`run.rs:47`), though nothing outside `launch.rs` uses it.
- **Fix.** Make the constant private to `launch.rs`, drop the re-export, and scan non-comment source lines for the bare `@targetRun.v2`.

#### F-10, minor: step 08's fixed tree is another step's fixture

- **Where.** `crates/vibra-workspace/tests/it/build_identity.rs:15-20`, `:59`, `:131`.
- **Breaks.** Step 08's row: "a fixed tree in the test, against a digest written in the test".
- **Shows it.** The tree is `include_str!` of the conformance case `V2-RUNTIME-slice-reads-twice`, which step 06 owns, and the expected toolchain text pins the embedded library's digest. Any fix of that fixture in step 10, or any edit of the library, moves `sha256:37cb…fa`, and the only way to get the new literal is to run the code.
- **Verdict on the literal.** It is not a bare copy today: `fixture_has_exactly_the_build_identity_fields_in_schema_order` rebuilds the preimage in the test from the framings of chapters 02 and 05 and hashes it, and both tests pass.
- **Fix.** Write the tree's bytes as constants of the test.

#### F-11, minor, against the guide: step 08's guide contradicts chapter 04

- **Where.** `docs/roadmap/v0.0.2/m4/steps/08-build-identity.md:46-51`, `:57`, and the entry-point row for `binding.rs:331`.
- **Breaks.** 04: `effects` is "the target's admission ceiling" and `grants` "the target's `grants` dict, as validated"; the guide says "`effects` from the entry's row; `grants` from the recipe identities". The guide's position "against: … an unreachable function's body that names no new operation" contradicts `digest`, "the SHA-256 of the exact bytes", and `revision`.
- **Fix.** Correct the three sentences. The code followed the chapter (`build.rs:266-273`; `unreachable_body_moves_sources_and_revision_but_not_registry`).

#### F-12, minor: two names

- **Where.** `crates/vibra-workspace/src/run.rs:72` and `crates/vibra-host/src/launch.rs:22`; `run.rs:453`, `:616`.
- **Shows it.** Two public types are named `Launch`, an enum of `vibra-workspace` and a struct of `vibra-host`, and the module documentation of `run.rs` links one while line 618 builds the other. `InterpreterFailure` is the bound on every executor's own ending.
- **Fix.** Rename before steps 30 and 32 name them: for instance `LaunchInputs` for the struct and `ToolEnding` for the enum of two tool endings.

### Brief item 3: verdicts on the notes

| Note | Verdict |
| --- | --- |
| Step 03, 1: `Interpreter::complete` overwrites by index; behaviour preserved, mechanism fragile | True on both counts. The index is right today. One thing the note does not say: the public `interpreter` plus `run_with` skips the overwrite and gives a different `RunOutcome`. F-03 |
| Step 03, 2: `run_with` bounds `E::Other: Into<InterpreterFailure>` | True, and it blocks nothing: `Run` has `Other = Infallible` and `From<Infallible>` is given (`run.rs:460-464`). An executor with an ending of its own must state it as unavailable or operational, which is all the document can say. Accept; rename (F-12) |
| Step 08: the guide says `effects` from the entry's row and `grants` from the recipe identities; the chapter decided | True. The code follows the chapter. F-11 |
| Step 08: the position "an unreachable function's body" holds for `registry` only | True, and the test says so by name. F-11 |
| Step 08: Q24 was ruled for a local dependency's content hash | Implemented as ruled, with a hand-framed expectation. The `@git` half has no code: F-07 |

### Brief item 4: can the seam carry steps 30 and 31 unchanged?

Yes for the signatures. I found no signature that a later step must change.

- **Stepper (30).** `prepare_target`, then `run_with(&mut WorldDriver, &mut Watched { entry: &mut Run { … }, … }, output)`. `Watched<Run>` has `Other = Infallible`, which satisfies the bound. `PreparedTarget` exposes what lowering needs: `program`, `shape`, `header`, `target_origin`, `plan()`, `ceiling()`. `Entry::enter` hands `Run` the bindings by leaf name and the first ordinal, as the architecture's `Run` expects.
- **Native (31), through the launcher (23).** `Launch` is exactly what `launch_data::decode` and the record give: plan, shape, ceiling, and a header of revision, target, and library. `Launched<Infallible>` carries the ending for `Exit::Launched`, the record, the trace, and the release log; `observed` and `document` take them without a `PreparedTarget`. `Watched` forwards all four members of `HostContext` (`launch.rs:332-359`; the trait has no fifth, `authority.rs:304-344`).
- **Build (26).** `PreparedBuild` is built from a `PreparedTarget` and its snapshot with public parts only, and `reachable_symbols` is public for the three-list comparison.

Two gaps stand beside the signatures: the ending's diagnostic (F-02, major), and the diagnostics of a watched interpreter run (F-03, which touches no compared document).

### Looked for and not found

- A second release, or a path after admission with none: `launch.rs:80-103` has one `release`, reached on every branch.
- A changed trace for a refused admission: equal, see the table above.
- A clock, environment, or file read in `launch`: none; its imports are `launch.rs:4-18`.
- A dict written out of key order reaching the record: the record is in dict order.
- A wrong marker for a nested dependency in `content_hash`: ruled out by the target-root rules of chapter 04.
- A history sentence in the two steps' sources: none found.
