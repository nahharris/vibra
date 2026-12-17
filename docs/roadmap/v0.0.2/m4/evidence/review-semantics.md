# M4 gate 2: review of the semantics

The review of step [28](../steps/28-review-semantics.md): steps 11 to 27 as
merged, before the comparison of the three executors is built on them.

| Reviewer | Model | Scope | Commit read |
| --- | --- | --- | --- |
| N | Neon 4 | steps 11, 13, 17, 19, 21 | `59215270` |
| Q | Astra 6.3 | steps 24 to 27, Q26, the nine expectations | `59215270` |
| P, first part | Astra 6.3 | steps 12, 14, 15, 16, 18, 20, 22, 23: invariants I11, I18, I23 | `59215270` |
| P, second part | Opus 5.5 | the same steps: every other invariant, the `unsafe` blocks, the notes | `59215270` |

The first part of P ended early: the content filter of its provider stopped
the run. It recorded no finding. The second part repeated two of its three
claims, and both held.

**Independence.** Astra built 11, 13, 17, 19, and 21, which N read. Fable
5.2 built 12, 14, 15, and 16; Opus built 18, 20, and 22 to 27. So Q read
steps another model built, and the second part of P read steps 18, 20, 22,
and 23 in a session that had not written them, but with the model that
had. Those four steps have the weaker review. The integrator (Opus 5.5,
orchestrating) ruled each finding, and wrote two small parts of what was
read: three plan positions of step 24 and the symbol input of the
descriptor in step 26, which Q-02 is about.

No reviewer found a checked source program that reaches a host operation
without its grant, or an unsound `unsafe` block. Q-01 is the one finding
that a checked source program reaches with a wrong result. Nothing ran on
Linux or macOS in the reviews.

## The questions of the step

| Question | Answer | Evidence |
| --- | --- | --- |
| Can a program reach a host operation without a grant the launch sequence installed? | No path found | second part of P, question 2; Q, answer 4 |
| Can a step end between a dispatch and its commit? | No | N, question 1 |
| Can a plan be changed after it is built? | No; the verifier admits a read of its cells, which traps | N, question 2; N-03 |
| Is there a checked form that lowers to something the interpreter does differently? | Yes: a constructed `Str` or `Bytes` | Q-01 |
| Does any index of a variant come from anywhere but a checked type? | No in the lowering; the entry's two `Option` indices are checked only in part | Q, answer 2; P-04 |
| Can the launcher be made to read a recipe from outside the executable? | No, on the linked system executable | first part of P, I18 |
| Is a refusal ever partial? | No refused form leaves an artifact; a failed link can leave a complete object in the work directory | Q, answer 3 |

## The invariants

One row per invariant of the step; the input and the outcome are in the
named reviewer's table.

| Invariants | Reviewer | Outcome |
| --- | --- | --- |
| I1, I4, I14, I17, I22, I24, I30 | P, second part | hold, with the gaps of P-02 and P-05 |
| I2 | P, second part | broken: P-01, P-04 |
| I3 | Q | broken by a program that lowers and then traps: Q-01 |
| I5, I6, I7, I8, I12, I16 | N | hold |
| I9, I10 | N, Q | hold |
| I13 | N | holds for a run that starts at ordinal 1: N-02 |
| I15 | N | holds for the spelling; N-01, N-04 |
| I11, I18, I23 | P, first part | hold |
| I25, I26 | Q | hold |
| I27 | Q | holds through the pipeline, not through the generator alone: Q-02, Q-04 |

## The nine expectations

Since the first gate (`81b73203`) one case directory changed,
`V2-RUNTIME-slice-tail-await`, by step 10 for N-03 of that gate. Reviewer Q
derived each of its changed fields again, one sentence per field, and every
value agrees. The other eight are unchanged. The nine linked harness
executables, at both quotas, equal the recorded documents under the
comparison the corpus uses.

## Rulings

`fix`: fixed in step [29](../steps/29-fix-semantics.md), with a test that
fails before the fix. `tabled`: not fixed at this gate, with the owner.

| Finding | Severity | What | Ruling |
| --- | --- | --- | --- |
| Q-01 | blocker | `Bytes([65u8])` and `Str([])` lower and verify, then trap at a host call: the interpreter packs the two library types, the lowering builds a wrapper | fix: the preflight refuses the two library constructors by name, by their library role, so a package's own wrapper is untouched; literals stay. The packing intrinsics are rows of the gap inventory (step 33) |
| P-01 | blocker | the verifier loses a value's class at a join and through a call | fix: a slot carries the set of parameters it may hold, united at a join, and a call's result has the classes of the arguments it may return. A-01 of the first gate ruled that classes are checked through transfers and joins, and this completes it |
| Q-02, P-02 | major | the generator emits, and admission accepts, a symbol list without operations the program performs; admission does not hold them to the ceiling either | fix, on both sides: the generator refuses a list without an operation of the program's bodies; admission holds the startup operations to the list and each listed operation's interface to the ceiling; the host routine refuses an operation the list lacks |
| Q-03 | major | a validated constant can hold a package's model inside a declared type, because the check of a constant reads a type's arguments and not its representation | fix, before task 3 of step 29: the check follows representations. Without it the rule of task 3 has no proof for checked IR that was not made from source |
| Q-04 | major | the build's symbol comparison can be removed and every test passes | fix: a fault supplied through the real build path, for both lists |
| Q-05 | major | `@tool.unavailable` for a form has no location, and 07 gives it "the whole form" | fix: the lowering's refusal carries the node's origin and the diagnostic its span. Step 26's guide is corrected; the three codes of the platform and the linker keep no location |
| Q-06 | major | a build file that cannot be read or written has no code, and its error names neither target nor toolchain | fix: the error names both, and a failed removal of the old executable is documented and tested. The code is tabled: Hannah, since it is a row of a published registry |
| Q-07 | major | the linked row "a refused descriptor starts nothing" cannot see a file opened for reading | fix: the row claims the status, the order, and no change; `atk_native_admission_before_startup`, which counts driver calls, holds the rest, and the guide names it |
| Q-08 | major | the architecture test accepts the bridge as a production dependency of `vibra-build` | fix: the test edge is asserted by its section, and the architecture's prose lists it |
| P-03 | major | nothing fails when a trap number, constant kind, or status changes without a new `ABI_VERSION` | fix: one literal table of the numbers and the position lists beside the version they belong to. A changed number then forces a new version, and admission refuses an archive of the old one |
| N-01 | minor | the launch record's decoder refuses a dangling or cyclic `after` and leaves every other disagreement to startup admission | fix: the decoder decides spelling, and startup admission decides the plan, so a bad `after` is reported by the code startup gives it |
| N-02 | minor | the invocation ordinal saturates at the largest `u64` | fix in words: I13 and the context say that a run starts at 1 and cannot reach the end. No trap is added |
| N-03 | minor | the verifier admits `Cell` and `Variant` on a plan | fix: both require an object that is not a plan |
| N-04 | minor | a reserved word is accepted as a leaf name in the launch record | fix: refused, as for a target's name |
| P-04 | minor | the entry's `Option` indices are accepted equal or out of range | fix: exactly `(0, 1)` or `(1, 0)`, in the verifier and at admission |
| P-05 | minor | three properties of the runtime have no test | fix: the initializer's frame and the bound on `resume`. Tabled: `SYSTEM_MEMORY_LIMIT`, which is the toolchain's choice and no contract; step 33 notes it |
| P-06 | minor | the contract of `nexus_switch` names the wrong bound | fix |
| P-07 | minor | the launcher forms a reference to the whole descriptor before it has checked the ABI | fix: the version is read through a raw pointer first |
| Q-09 | minor | a comment says the record holds its leaves in startup order | fix: the comment, and both orders pinned on one case |
| Q-10 | minor | step 26's validation builds one of the two archives its tests need | fix |

Two notes were left open by the reviewers and need no ruling: 15.5, a
claim about the lowering that the second part of P placed outside its
scope, and the time an unoptimized build takes to compile a function of
3,000 blocks.

The reviews follow as the reviewers wrote them, with paths made relative
to the repository.

## Reviewer N

- **Model:** `gemini-4-neon`
- **Commit:** `59215270ec60879bd3589f95bac05659b41e384e`
- **Worktree:** `.worktrees/m4-28-n`
- **Scope:** steps 11 (`lower-core`), 13 (`launch-data`), 17 (`ir-plans`), 19 (`lower-guards`), 21 (`ir-host`)

### Commands run

| Command | Exit |
| --- | --- |
| `git rev-parse HEAD; git log --oneline -n 22` | 0 |
| `cargo test --locked --offline -p vibra-nexus-eval --test it probe_ -- --nocapture` (Batch 1: I12, I13, I10, I9, I14) | 0 (6 passed) |
| `git log -n 1 --stat c4a3ad6a; git log -n 1 --stat 880392a4; git log -n 1 --stat 7db63c03; git log -n 1 --stat 1661ce55; git log -n 1 --stat 806fed10` | 0 |
| `git show c4a3ad6a -- crates/vibra-build/tests/it/refusal.rs crates/vibra-lower/tests/it/closed.rs crates/vibra-lower/tests/it/programs.rs; git show 880392a4 -- crates/vibra-nexus-bridge/tests/it/hygiene.rs; git show 7db63c03 -- crates/vibra-lower/tests/it/closed.rs crates/vibra-lower/tests/it/source.rs` | 0 |
| `git show 1661ce55 -- crates/vibra-nexus-eval/tests/it/main.rs crates/vibra-nexus-eval/tests/it/methods.rs crates/vibra-exec/tests/it/intrinsic.rs` | 0 |
| `cargo test --locked --offline -p vibra-lower --test it probe_ -- --nocapture` (Batch 2 run 1: `probe_q3d` hit `Bool.Equatable.equal` -> `Expr::Match`; 5/6 passed) | 101 |
| `cargo test --locked --offline -p vibra-lower --test it probe_ -- --nocapture` (Batch 2 run 2: fixed `probe_q3d` + added `probe_q3e`, `probe_i5b`) | 0 (8 passed) |
| `cargo test --locked --offline -p vibra-host --test it probe_ -- --nocapture` (Batch 3: I15, Q4, I16; after fixing test helper imports/names) | 0 (3 passed) |
| `git show c4a3ad6a -- crates/vibra-lower/tests/it/main.rs; git status -s` | 0 (clean) |

### Findings (most severe first)

#### `N-01` — `minor`: `launch_data::decode` accepts individually valid parts that disagree, while asymmetrically rejecting dangling/cyclic `after` as Fact 6 (`LaunchRecord`)

- **File:** `crates/vibra-host/src/launch_data.rs:483-526` (and consumer `crates/vibra-nexus-bridge/src/admission.rs:463-489`)
- **Broken / tense contract:**
  - `docs/spec/06-runtime.md:1853-1857`: *"Before startup or any program action, the runtime MUST check ... the driver and binding policy requirements."*
  - `docs/roadmap/v0.0.2/m4/spec-questions.md` Q8: Fact 6 (`launch record`) checks the envelope and recipe identities; Fact 7 (`binding policy requirements`) checks that each recipe decodes under the broker's requirements; startup admission validates the plan.
- **What happens:**
  1. `launch_data::decode` returns `Ok((record, plan, shape))` for records whose envelope and recipes are each canonically valid VIBON yet mutually disagree: `TypeNotIssued` (leaf interface vs recipe provider), `KindNotAccepted` (provider vs resource kind), `MissingPolicy`, `UnexpectedPolicy`, `ForeignRoot` (policy rule root != leaf name), `UnknownSource` + `AfterLacksSource`, `RepeatedAfter` (`after: [@args @args]`), `RowOutsideCeiling`, and `StartupStepOutsideCeiling`. Descriptor admission (`vibra_nexus_bridge::admission::admit`) therefore admits all 9; safety is still preserved because `vibra_host::launch::launch` immediately calls `startup::admit` (`BindingPlan::validate` + `outside_ceiling`), which refuses all 9 before acquiring any resource.
  2. Asymmetrically, `launch_data::decode` calls `plan.order()` at `launch_data.rs:520-523` and rejects dangling (`after: [@missing]`) or cyclic (`@a <-> @b`) `after` lists with `RecordError::Field("after")`. Because `admission.rs:471` reserves only `RecordError::Recipe(_)` for Fact 7 (`Fact::Policy`), a cyclic or dangling `after` inside a recipe is reported as a Fact 6 (`Fact::LaunchRecord`) failure instead of Fact 7 (`Fact::Policy`) or `@grant.bindingCycle` at startup admission.
- **Smallest reproducer:** Encode a `LaunchRecord` with leaf `@notes` (`operationInterface: @std.fs.DirReadText`) and recipe `{provider: @host.env.args resource: {kind: @processArguments} after: []}` (plus matching `recipeIdentity`): `launch_data::decode` returns `Ok`, while `startup::admit` returns `Err(AdmissionRefusal::InvalidPlan([TypeNotIssued]))`. Conversely, encode leaf `@args` with `after: [@missing]`: `launch_data::decode` returns `Err(RecordError::Field("after"))`. (All 9 disagreeing cases + dangling/cyclic asymmetry reproduced in Batch 3 `probe_q4b_valid_parts_that_disagree`.)
- **Proposed fix:** Choose one boundary consistently: either (a) run `plan.validate()` and ceiling checks in `launch_data::decode` (returning `RecordError::Recipe(leaf)` for per-leaf binding/policy/after faults so Fact 7 owns them, and `RecordError::Field("ceiling")` for ceiling violations), or (b) if plan validation intentionally belongs solely to `startup::admit`, stop rejecting dangling/cyclic `after` as `RecordError::Field("after")` in `launch_data::decode` (return `plan.leaves` directly and let `startup::admit` report `@grant.bindingCycle` / `@grant.invalidBinding` uniformly).

#### `N-02` — `minor`: Invocation ordinal saturates at `u64::MAX`, allowing two distinct awaits to share one ordinal

- **File:** `crates/vibra-nexus/src/context.rs:493,698` (matching `crates/vibra-interp/src/plan.rs:153`; noted in `gate2-notes.md` step 17 note 2)
- **Broken sentence:**
  - `docs/roadmap/v0.0.2/m4/architecture.md` I13: *"At most one dispatch carries an invocation ordinal"*
  - `docs/spec/06-runtime.md`: *"Every started `await` takes the next ordinal."*
- **Smallest reproducer:** Call `Run::enter_in_at(&mut ctx, ..., u64::MAX - 1)` on a program that awaits a host-reading plan twice (reproduced in Batch 1 `probe_i10_ordinal_saturation_repeats_ordinal`: both awaits and their host dispatches received ordinal `u64::MAX`).
- **Severity rationale:** Unreachable from ordinal `1` in practice ($2^{64}$ awaits), matches `vibra-interp`, and chapter 06 defines no overflow trap; reachable only through `enter_in_at` with an initial ordinal near `u64::MAX`.
- **Proposed fix:** Either specify saturation or add a `checked_add(1)` overflow trap (`InvalidHostValue` / `InvalidCheckedProgram`) in both `vibra-nexus` and `vibra-interp`.

#### `N-03` — `minor`: `vibra_exec::verify` accepts `Inst::Cell` and `Inst::Variant` on a `Plan` slot (trapping only at runtime)

- **File:** `crates/vibra-exec/src/verify.rs:804-815` (and `crates/vibra-exec/src/verify.rs:138`)
- **Observation:** `Inst::Cell` and `Inst::Variant` check `ExpectedClass::Ref`, which admits `ClassMask::OBJECT | ClassMask::PLAN`. A verified program can therefore execute `Inst::Cell` on a `Plan` and pass `verify()`, hitting `Trap::InvalidCheckedProgram` at runtime in `Store::open_cells` (`crates/vibra-nexus/src/store.rs:566`) rather than failing verification. Plan immutability (I9) still holds because `Store::open_cells` and `Store::variant` trap before reading or writing any cell, and `vibra-lower` never emits `Cell`/`Variant` on a plan.
- **Smallest reproducer:** Build a `Function` executing `Inst::Plan` into `Slot(0)` followed by `Inst::Cell { dst: Slot(1), object: Slot(0), index: 0 }`: `verify(&program)` returns `Ok(())`, and stepping traps with `Trap::InvalidCheckedProgram` (reproduced in Batch 1 `probe_i9_cell_and_variant_on_plan`).
- **Proposed fix:** Introduce `ExpectedClass::Object` (`ClassMask::OBJECT`) for `Inst::Cell` and `Inst::Variant` so the verifier rejects plan inspection statically.

#### `N-04` — `minor`: `launch_data::read_leaves` accepts reserved words (`@if`) as leaf names, unlike `target`

- **File:** `crates/vibra-host/src/launch_data.rs:400` vs `:441`
- **Observation:** `envelope` checks `!is_identifier(word) || is_reserved_word(word)` for `target` (rejecting `@if`), whereas `read_leaves` checks only `!atom.trim_start_matches('@').split('.').all(is_identifier)` and accepts `name: @if` (reproduced in Batch 3 `probe_q4a_canonical_spelling_and_reserved_leaf_names`).
- **Proposed fix:** Reject reserved-word segments in `read_leaves` with `atom.trim_start_matches('@').split('.').any(is_reserved_word)` if grant leaf names follow the same identifier rules as target names.

### Invariants attacked

| Invariant | Input tried | Outcome |
| --- | --- | --- |
| I12 | (1) Real `vibra-host` broker reading 200-byte ASCII file under tight arena budget where UTF-8 fits `room` (~500 B) and broker issues pending `Receipt`, while `reply::accept` exhausts on the 1024-byte UTF-32 `kind::STR` block; (2) custom `HostContext` whose `commit` returns `Err(InvalidHostValue)` | **Held.** (1) `Context::host` halts with `MemoryExhausted` without calling `commit`, trace has 0 `@host` events for the read, `launch` cleanly releases grants; (2) `commit` fault immediately traps `InvalidHostValue` and halts run. |
| I13 | 3-level nested chain (`entry` -> `await outer` -> `fn` + `Global` + `await inner` -> host read, then tail `await` of same plan again) under exact invocation limits 2 and 1, at `quota = 1` and `UNBOUNDED`; plus saturation probe at `first_invocation = u64::MAX - 1` | **Held** under normal ordinals (limit 2 admits 2 dispatches; limit 1 refuses 2nd with 0 extra reads; `quota = 1` matches `UNBOUNDED`). **Minor edge (`N-02`):** starting at `u64::MAX - 1` saturates and repeats `u64::MAX` on the 2nd await. |
| I10 | Same 3-level chain with `fn` call, `Global` initializer inside awaited proc, plain `await`, and double tail `await` onto host read | **Held.** `Global` and `fn` take no ordinal; plain `await` and tail `await` assign exact `(invocation, parent)` pairs `[(4, Some(3)), (6, Some(5))]` matching chapter 06 at both quotas. |
| I6 | Complex guard & nesting programs (guarded consequences, nested `let … else` inside fallbacks with exit guards, guarded callees in tail position with/without exit guards, bare `where`/`ensures`, deep `let`/`let … else`) verified with `vibra_exec::verify` | **Held.** Every lowered program passed `vibra_exec::verify`. |
| I8 | Differential execution (`agrees`, `vibra-interp` vs `vibra-nexus-eval` at `quota = 1` and `UNBOUNDED`) across all Q3 guard paths (`probe_q3a`–`probe_q3e`), bare `where`/`ensures`, and deep nesting | **Held.** Return values, call traces, and trap-freedom matched `vibra-interp` at both quotas. |
| I9 | Attempted `Inst::Cell` on a `Plan` slot; audited `Store::alloc`, `Store::open_cells`, `Store::set_cell`, `Store::plan`, `vibra-native`, `vibra_exec::Inst` | **Held.** No mutation is possible (`Store::open_cells` and `Store::alloc` reject `kind::PLAN`; no `SetCell` instruction exists). Minor verifier note `N-03`: `verify` allows `Inst::Cell` on `Plan` and lets runtime trap it. |
| I15 | Canonical spelling attacks (unsorted/duplicate rows, `limits: {}`, non-normalized policy, reserved target `@if`, reserved leaf `@if`), plus all 9 individually-valid-but-disagreeing record combinations and dangling/cyclic `after` | **Canonical spelling held** (`encode(decode(b)) == b`). **Minor findings `N-01` & `N-04`:** `decode` accepts 9 disagreeing-parts records (caught later by `startup::admit`), rejects dangling/cyclic `after` as `Field("after")` (Fact 6 instead of Fact 7), and accepts reserved leaf `@if`. |
| I14 (stale grant) | (1) Same-broker wrong-generation `GrantToken` (stale after release/reissue); (2) freed-and-reused arena `Ref` offset overwritten by `kind::TUPLE` holding `i64(0)` | **Held.** Both trapped `InvalidHostValue` at the `await` origin with 0 host reads performed. |
| I16 | 3-leaf plan (`@a`, `@b`, `@c`) tested on `Entered::Trap`, `Entered::MemoryExhausted`, and failed startup on leaf 3 with leaf 1's `driver.release` returning `Err("close failed")`; workspace grep for `startup::start` / `startup::release` / `launch::launch` | **Held.** `launch::launch` is the sole non-test caller of `startup::{start,release}` across the workspace; all acquired resources released in exact reverse order (`[3,2,1]` / `[2,1]`); failed release logged without altering `BindingStatus::Released` or `Ending::StartupFailed`. |
| I7 | Bare `ensures` on `fn` and bare `where` invariant (no `else`) on wrapper `type One of U8 where ... endtype` | **Held.** Bare `ensures` produces identical lowered IR (modulo origins) to unguarded source; bare `where` emits 1 block (`Build(Wrapper)` + `Return`) with zero branches and zero predicate calls. |
| I5 | Depth-500 `let` chain and depth-200 nested `let … else` chain lowered and verified on a 256 KiB stack thread (plus existing `atk_native_lower_iterative` with depth `source_nesting_limit` and 100k `Sequence`) | **Held.** Both lowered and verified cleanly on a 256 KiB stack; `Walk`, `emit::Frame::run`, `layout::{consequence,subject_type,pattern_parts}`, and `is_one_arm_irrefutable` are all iterative. |

### Answers to the 5 questions

1. **Can a step end between a dispatch and its commit?**
   **No.** Both `Evaluator::step` (`crates/vibra-nexus-eval/src/lib.rs:230-241`) and compiled `Terminator::Host` (`crates/vibra-codegen/src/function.rs:695-744` -> `crates/vibra-nexus-bridge/src/routines.rs:570-629` `nexus_host`) execute `Terminator::Host` inside a single synchronous `Context::host` call (`crates/vibra-nexus/src/context.rs:765-866`) within one step. `self.broker.host(...)`, `reply::accept(...)`, `set_slot(...)`, and `self.broker.commit(receipt)` execute in one straight-line Rust function with no yield or step boundary between them. If `reply::accept` exhausts memory or traps, `commit` is never called; if `commit` faults, `Context::host` traps `InvalidHostValue` and halts immediately.

2. **Can a plan be changed after it is built?**
   **No.** `Store::plan` (`crates/vibra-nexus/src/store.rs:593-610`) stores a `kind::PLAN` block with fixed `fn_idx` and capture cells. `vibra_exec::Inst` has no mutation instruction; `Store::alloc` and `Store::open_cells` (`store.rs:562-569`, guarding `cell` and `set_cell`) reject `kind::PLAN`; `vibra-native` rejects `kind::PLAN`; and `Context::transfer` copies captures into the callee frame without mutating the plan. (See `N-03` for the verifier accepting `Inst::Cell` on a plan and delegating to the runtime trap.)

3. **Can the guard blocks run a predicate or a consequence twice, or skip one, on a path no row holds (guarded consequence; `return` inside nested block or fallback reaching exit guard; guarded callee in tail position)?**
   **No.** Traced in `crates/vibra-lower/src/emit.rs:200-247,270-320,804-840,965-985` and probed in Batch 2 (`probe_q3a`–`probe_q3e`):
   - *Guarded consequence:* `frame.exit` is `None` during `entry_guard` (`emit.rs:200-202`) and cleared with `frame.exit.take()` before `exit_guard` (`emit.rs:236`), so a failing entry guard skips the body and outer exit guard, and a failing exit guard returns the guarded consequence's result directly without re-entering the outer exit guard.
   - *Exit guard from nested blocks / fallbacks:* every `Expr::Return` routes through `return_value` (`emit.rs:270-282`) to `Terminator::Jump(exit_block)` (moving `value` into `candidate` when `value != candidate`). In `pattern()` (`emit.rs:976-982`), `Task::Return(fallback, dst)` is skipped once the fallback's own `return` clears `self.current`, while `Task::Success` restores the matched block. Nested `let … else` inside a `let … else` fallback verified and ran the exit predicate and consequence exactly once on all 5 paths.
   - *Guarded callee in tail position:* `transfer()` (`emit.rs:812`) emits `TailCall` only when `tail && self.exit.is_none()`. Callers without an exit guard tail-call/tail-await the guarded callee (callee guards run once); callers with an exit guard emit `Call` -> `Jump(exit_block)` (callee guards run once, then caller exit guard runs once).

4. **Does the launch record's decoder accept two spellings of one record, or a record whose parts are each valid and disagree?**
   - **Two spellings: No.** `envelope` (`launch_data.rs:468`), `recipe::decode` (`recipe.rs:820`), and `decode_origins` (`launch_data.rs:569`) all enforce exact byte round-trip equality (`encode(decode(b)) == b`).
   - **Valid parts that disagree: Yes (`N-01`).** `launch_data::decode` accepts all 9 disagreeing combinations tested (`TypeNotIssued`, `KindNotAccepted`, `MissingPolicy`, `UnexpectedPolicy`, `ForeignRoot`, `UnknownSource`/`AfterLacksSource`, `RepeatedAfter`, `RowOutsideCeiling`, `StartupStepOutsideCeiling`), leaving rejection to `startup::admit`, while rejecting dangling/cyclic `after` as `RecordError::Field("after")` (Fact 6). Also `read_leaves` accepts reserved leaf names like `@if` (`N-04`).

5. **Does the contract-call change of step 11 (`contract_targets`) lose any target the program can reach?**
   **No.** `static_target` / `sealed_target` / `contract_targets` (`crates/vibra-ir/src/module_set.rs:375-429`) mirrors interpreter dispatch (`crates/vibra-interp/src/machine.rs:1615-1683`):
   - Open receivers or arguments (`Type::is_open` iteratively walks all nested components) and structural conformance without a named `impl` (`Atom`, `AtomSingleton`, `Tuple`, `Record`) fall back to `all_member_targets`.
   - Closed concrete receivers with a coherent named `impl` select the exact same implementation or inherited default as `resolve_contract` (and fall back to `all_member_targets` on any unresolved bound).
   - Interface-value receivers fall back to `all_member_targets` unless `sealed_target` sees zero `impl`s of `call.interface` and a host-bound default; since operation interfaces have no structural conformance and are rejected in `Constant` (`crates/vibra-ir/src/constant.rs:35-58`), only a sealed grant can inhabit that interface.
   - Confirmed commit `c4a3ad6a` touched zero conformance expectations (`git log -n 1 --stat c4a3ad6a`).
   - **Check on Hannah's 2026-12-14 RTA note (`gate2-notes.md:200`):** For *operation interfaces*, `Expr::WidenToInterface` is indeed the sole path by which a package value becomes an interface value (`Constant` forbids operation interfaces, `rebox_enter` only re-boxes an existing `Repr::Interface`, entry parameters are sealed grants, and defaults/closures are checked `Node`s). For *non-operation interfaces*, `Constant` (`Value::Interface` in `crates/vibra-ir/src/encode.rs:663`) is a second path, so any future RTA over non-operation interfaces must also inspect `Expr::Literal(Constant)` in bodies, defaults, and globals.

### Verdicts on notes in scope (`gate2-notes.md`)

- **Step 13 (launch-data):**
  - Note 1 (leaves in parameter order; startup order derived via `BindingPlan::order`; permuted record refused at admission fact 8): **Accept** (with caveat `N-01`: dangling/cyclic `after` is rejected as Fact 6 `Field("after")` while other invalid-plan disagreements pass `decode` to `startup::admit`).
  - Note 2 (`@launchRecord.v1`, `operationInterface`, chosen size/count/depth bounds): **Accept** (verified `RECIPE_DEPTH = 2 + 2 * MAX_DEPTH` and `MAX_STRUCTURE` cover maximum valid normalized policies and origin tables; minor note `N-04` on reserved leaf names).
- **Step 11 (lower-core):**
  - Note 1 (`Expr::Global` in slice via `Terminator::Global`): **Accept** (verified `Global` takes no invocation ordinal and shares module-value initialization semantics).
  - Note 2 (`contract_targets` static selection; no corpus expectation/digest moved): **Accept** (proven sound against `machine.rs:1615-1683` and confirmed zero conformance diffs in `c4a3ad6a`).
  - Note 3 (`vibra-build` `refusal.rs` expects `form::OTHER_LITERAL` for `I32`): **Accept**.
  - Note 4 (`nothing_lowers` -> `first_forms_and_refusals`; SLICE 17, REFUSED 28): **Accept** (verified no fixture or assertion lost).
  - Note 5 (direct stepper tests while corpus/native unavailable): **Accept**.
- **Step 17 (ir-plans):**
  - Note 1 (ordinal 0 is `InvalidHostValue` before any step): **Accept**.
  - Note 2 (ordinal saturates at `u64::MAX` via `saturating_add`): **Flagged as `N-02` (`minor`)** — matches `vibra-interp`, unreachable from 1, but breaks I13 via `enter_in_at(u64::MAX - 1)`; either document saturation in 06 or trap on overflow in both executors.
  - Note 3 (interpreter/stepper ordinal parity in `vibra-conformance`): **Accept**.
- **Step 19 (lower-guards):**
  - Note 1 (one `requires` and one `ensures` per declaration; two-guard row uses nested guarded functions): **Accept** (matches chapter 02).
  - Note 2 (bare guard at plan construction compared as checked programs in step 19, lowered in step 24): **Accept** (step 24 landed `bare_guard_of_a_procedure_adds_no_code` comparing whole lowered programs).
  - Note 3 (`OTHER_INTRINSIC` in `REFUSED` carrying row symbol in `LowerError::UnsupportedIntrinsic`): **Accept**.
- **Step 21 (ir-host):**
  - Note 1 (`Terminator::Host` holds `HostOp`; verifier checks `HOST_ROWS`): **Accept**.
  - Note 2 (`Program::host_symbols` non-`const`): **Accept**.
  - Note 3 (interpreter parity in `vibra-conformance`): **Accept**.
  - Note 4 (`hygiene.rs` `a_host_request_is_made_in_one_place` allows exactly one `.host(` and one `.commit(` inside `Context::host`): **Accept** (verified assertion strength was preserved and refined, not weakened).
  - Note 5 (14 operations in `HOST_ROWS`; `fs.metadataStat`, `time.nowWall`, `time.nowMonotonic` deferred to step 33 gap inventory): **Accept**.

### Existing tests checked for lost assertions

Inspected every modified test file across all 5 commits in scope:
- `c4a3ad6a` (step 11): `crates/vibra-build/tests/it/refusal.rs`, `crates/vibra-lower/tests/it/{closed.rs,main.rs,programs.rs}` — **no lost assertions** (`nothing_lowers` -> `first_forms_and_refusals` kept all fixtures and added `SUBFORMS` + `atk_native_form_list_closed` + `atk_native_lower_iterative`).
- `806fed10` (step 13): new `crates/vibra-host/tests/it/launch_data.rs` only — **no existing tests altered**.
- `1661ce55` (step 17): `crates/vibra-exec/tests/it/intrinsic.rs`, `crates/vibra-nexus-eval/tests/it/{main.rs,methods.rs}` — **no lost assertions** (shared helpers moved to `support/stepper.rs`; `methods.rs` added explicit `Callee::Plan` arm-swap check).
- `7db63c03` (step 19): `crates/vibra-lower/tests/it/{closed.rs,source.rs}` — **no lost assertions** (added `checked_function_is_read_whole`; updated `static_contract_reaches_only_u8_equality` from refusal to full differential execution + intrinsic origin check; updated invariant refusal fixture from `0u8` to `0i32` now that `INVARIANT` is lowered).
- `880392a4` (step 21): `crates/vibra-nexus-bridge/tests/it/hygiene.rs` — **no lost assertions** (`a_host_request_cannot_be_made` updated to `a_host_request_is_made_in_one_place`, strictly verifying `definitions == 1`, `calls == [".host(", ".commit("]` exclusively inside `pub fn host(`, and no other `broker` access in `vibra-nexus`).

## Reviewer Q

Detached HEAD `59215270ec60879bd3589f95bac05659b41e384e`, Windows x64, PowerShell. Read-only review of 24–27 and Q26. Findings are for the integrator to rule on.

### Commands and exit codes

- `git rev-parse --show-toplevel`, `git rev-parse HEAD`, `git status --short --branch`, `git log --oneline -16`, `git diff --stat 81b73203..HEAD -- 'conformance/cases/*slice*'` — 0. No changes at entry. Only the tail-await case changed.
- Scoped file reads and Git inspection run from the assigned worktree. Cargo commands below use `--locked --offline`. A preliminary listing found no target directory before the builds.

- `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` and `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` — 0 each, before the build tests. No bridge or runtime edits.
- `cargo test --locked --offline -p vibra-build --all-features` — 0, 3 unit and 34 integration, also 0 after restoration. `cargo test --locked --offline -p vibra-lower --all-features` — 0, 7 unit and 53 integration after restoration.
- `cargo test --locked --offline -p vibra-conformance --test it lowered_` — 0, four reference comparisons. `cargo test --locked --offline -p vibra-conformance --test it architecture_boundary` — 0, 29 checks. Both repeated on the restored tree.
- `cargo test --locked --offline -p vibra-workspace --all-features --test it slice_fields` — 0, three tests. Same command with `build_identity` — 0, 15 tests. `cargo test --locked --offline -p vibra-nexus-bridge --all-features --test it atk_native_admission_before_startup` — 0, one test.
- With only ProgramFiles(x86) pointing to target/noVS in a fresh PowerShell process, `target/debug/deps/it-8ffb82e9f4ffdcd5.exe --exact executable::the_executable_runs_alone_in_an_empty_directory` — 101 as intended. `target/tmp/slice/V2-RUNTIME-slice-required-refused/Harness.exe one` with its world on stdin — expected 1003.
- Temporary `cargo test --locked --offline -p vibra-conformance --test q28 -- --nocapture --test-threads=1` — 101, 11 passed and two deliberate differential failures (Q-01). Initial smaller run exposed the same two failures. Filtered runs with `more_`, then `more_nine` and `more_lib` — 0. `cargo test --locked --offline -p vibra-build --test q28 -- --nocapture --test-threads=1` — 101, three passed and one deliberate negative failed (Q-02), including the expanded independent symbol omissions. `cargo test --locked --offline -p vibra-lower --lib q_late_refusal -- --nocapture` — 0.
- Temporary `cargo test --locked --offline -p vibra-build --lib q_reject_missing_startup` with fault injection — 0 with comparison, 101 without it. `cargo test --locked --offline -p vibra-build --all-features --lib --test it -- --skip q_reject_missing_startup` without comparison — 0. `target/debug/deps/it-0aef4752d74e3aa6.exe architecture_boundary` — 0 promoting the test edge and 101 deleting it as a control.
- Inspected step diffs with `git show`, `git diff -U0` and `git log` — 0. Read files with Get-Content, Select-String and rg. Exploratory searches included no matches (1) and nonexistent or wildcard paths (2), retried against explicit files. Restored each temporary tracked edit using `git checkout --` and reset LastWriteTime. Removed both probe files and target/tmp/q28. `git diff --check` and `git status --short --branch` — 0, clean detached HEAD. The suite runs here were scoped to the review, not a full workspace gate.

### Invariant probes

| Invariant | Additional input | Outcome |
| --- | --- | --- |
| I29 | In a fresh process pointed only ProgramFiles(x86) at target/noVS, leaving the real SDK discoverable. Ran the ordinary standalone-copy row without the hidden-tools marker. | Expected failure 101, @tool.missingLinkTool and vswhere.exe at linked.rs:131. No silent skip. The normal run discovers both tools. No actual Linux or macOS run. |
| I3 | A reachable unawaited list containing other() with an omitted labelled default, after a valid plan. Separately, constructed Bytes and Str as write operands. | Default was named Expr::Default and build_target created no work directory or executable. The two special wrappers instead passed preflight and verification and produced executables that trap (Q-01). |
| I9 | Module value Option.some(Later(pureByte(8u8))) with a wrapped plan extracted once and awaited twice inside arguments. Store two copies of the resulting pick plan in a list and await the binding twice. | The interpreter, stepper and linked harness agreed on the full document at both quotas. Exactly the three intended writes, stdout nza, applicationCode 5. |
| I10 | pick(await mark(out "n" await plan) z: await mark(out "z" 5u8) a: await mark(out "a" await plan)), with z and a in reverse of layout order. | Host (invocation,parent) pairs (4,3), (6,5), (9,8). Full origins and documents matched on all three. No tail transfers while doing argument or result construction. |
| I25 | A second module of the binary, unused by main, imports a declaration from a sibling library. That declaration imports a path dependency's declaration. Added unimported library and dependency modules, then changed just the latter. Captures under two paths including a space and é, staging dropped before identity. | Same canonical bytes and digest under both paths. Precisely the two binary modules plus the two imported modules listed. Editing only the unimported dependency retained that list and changed the identity. |
| I26 | Generated 192 reachable functions word0 through word191, each returning distinct UTF-8 text. The entry calls each in turn. Three separate captures under different roots. | All 193 functions, 192 constants, 771 origins. All three 133,045-byte Windows COFF objects byte-identical, each admitted via image::descriptor. |
| I27 | Two directory leaves read arguments at startup. The body also awaits EnvReadArgs.read and builds a never-awaited DirReadText.read plan. Order extra, notes, args differs from startup args, extra, notes. Separately passed an empty symbol vector straight to emit on reads-twice. | Normal build deduplicates, sorts and admits exactly env.readArgs and fs.readText, the same as the identity. Direct emission admits and executes with neither recorded (Q-02). |

### Findings

#### Q-01 · blocker · Constructed Bytes and Str trap on verified host calls

`crates/vibra-lower/src/lib.rs:661-669` admits every wrapper. `crates/vibra-lower/src/emit.rs:522-530` emits an ordinary Wrapper containing a List. Compare `crates/vibra-interp/src/machine.rs:1135-1140`, which packs the two library types specially, and `crates/vibra-nexus/src/reply.rs:41-43`, which needs STR or BYTES. Chapter 06, Traps, says “No trap can be triggered by user data in supported checked source.” The architecture also promises “Lowering preserves meaning” on the slice.

Use a binary with effects [@std.io.StdoutBytes], grants [@out: {provider: @host.io.stdout resource: {kind: @processStream} after: []}], and {format: @hostWorld.v2}.

```vib
use @std.process.ExitCode enduse
use @std.io.StdoutBytes enduse
proc main takes {out: StdoutBytes} returns code: ExitCode performs {StdoutBytes}
  do
    let _ be await StdoutBytes.write(out Bytes([65u8])) endlet
    return ExitCode(0u8)
endproc
```

On the interpreter this writes 65 and returns 0. At quota one and unbounded the stepper traps with @runtime.invalidCheckedProgram, no origin or output. The linked harness exits 1001 with the same trap and an empty dispatch list. Substituting StdoutText throughout and Str([]) as payload reproduces it. A literal "é" succeeds on all three. Both failures lower and verify, with Build List → Build Wrapper → Plan → Call → Host.

Proposed fix — refuse these two library constructors by name in preflight until their actual pack operation is supported. Use the library role, to keep user wrappers unchanged. Keep literal Str supported. Add both source programs as refusal tests with zero allocations, or full differential tests if implementing the conversions.

#### Q-02 · major · Direct emission can omit every required symbol

`crates/vibra-codegen/src/emit.rs:152-162`, `crates/vibra-codegen/src/descriptor.rs:188,211,247-249`, `crates/vibra-nexus-bridge/src/admission.rs:596-615`. Chapter 06, Registry versioning, says “A build records the exact symbols it requires and the derived registry minor” and “The symbols a build requires are the host operations of the members reachable from its entry and those its startup plan performs.”

Use `object.rs::object_with_origins` on V2-RUNTIME-slice-reads-twice with the original origins and only `Inputs { symbols: vec![], .. }` changed. `emit` succeeds with a verified Host program. COFF readback reports [] and OwnedProgram admits it. Linked the actual object to the harness and ran with “one” and its world. Status 0, one env.readArgs and two fs.readText events, dispatches 4 and 6. No binary patch. The old generator obtained the body set directly. The new API trusts the caller for both body and startup. Registry admission validates only the supplied list.

This is a producer consistency gap at the public emit/link seam. The normal build_object path passed, and all operations still need grants. It does not establish that an old runtime actually lacks a current row. Proposed fix — derive or validate the canonical union and minor against the verified program and startup operations before emission, or bind those inputs together in a checked constructor. Test omissions of body and startup independently and a surplus symbol. Keep deliberate malformed admission fixtures separate.
#### Q-03 · major · A validated constant can introduce a model without a widening

`docs/roadmap/v0.0.2/m4/steps/29-fix-semantics.md:35-44` says “A value of a package's type becomes an interface value only by `Expr::WidenToInterface`”. Chapter 03:228-234 says “A type that holds a grant is not `Encodable`” and includes a declared type's representation. In `crates/vibra-ir/src/constant.rs:35-54`, `ty.visit` sees a declared type's arguments but misses its body. See also `expr.rs:1285-1291`, `module_set.rs:709-715` and `encode.rs:663-672`.

Use the U8 Model and the DirReadText implementation from `crates/vibra-lower/tests/it/host.rs:295-312` (read returns notFound), and the notes and args project. Add these definitions and use the held value to read a.txt, returning 7 on error and 0 on success.

```vib
type Envelope of DirReadText endtype
fn fetch takes {v: DirReadText} returns r: Envelope do return Envelope(v) endfn
```

In main, `let Envelope(held) be fetch(notes) endlet`. Use `{format: @hostWorld.v2 args: ["/home"] files: ["/home/a.txt": "text"]}`. In memory replace only fetch's body with Return(Literal(c)), where c is

```rust
Constant::new(envelope_ty, Value::Wrapper(Box::new(Value::Interface {
    held_type: model_ty,
    held: Box::new(Value::Wrapper(Box::new(Value::U8(1)))),
}))).unwrap()
```

Reconstruct ModuleSetParts from the same library, types, interfaces, globals, modified functions and implementations. Both CheckedModuleSet::try_new and CheckedProgram::for_entry succeed. Zero reachable WidenToInterface nodes, held type conforms, the interpreter takes the model path (7, no file event). The current static target is None and lowering refuses “non-static contract call”. Removing the impl and repeating still validates the literal, even though widens is then false. That call key now resolves to std.fs.DirReadText.read. The interpreter rejects the value at ingress with invalidCheckedProgram before the call, and lowering refuses “other literal”.

This breaks the proposed proof for validated IR. I found no such injection through source, no successful dispatch of a model to the host, and no native execution of this literal. Reject operation-interface constants through representation-aware validation, sharing the grant-holding traversal and preserving callable exceptions. Check held-type evidence at validation. Test both reconstructed sets, and keep step 29 conservative for any remaining non-widening source of model values.
#### Q-04 · major · The symbol comparison can be disconnected without a test failure

Step 26:81 requires “the replaced list fails the build”. `crates/vibra-build/src/pipeline.rs:105-108,270-311` checks the lists in production but its negative tests call check_symbols directly. This gap is reproducible and a test can close it.

In a unit build insert immediately before the call, with a test-only, per-thread Cell<bool> flag initially false,

```rust
#[cfg(test)]
let descriptor = if Q_FAULT.take() { vec!["fs.readText"] } else { descriptor };
```

Set the flag once and call build_object on V2-RUNTIME-slice-reads-twice and x86_64-pc-windows-msvc. Assert Err(BuildError::Symbols { list: "the descriptor", .. }). With the check this passed. Removing only its call failed that test. All existing 3 unit and 34 integration tests still passed with the call removed. The fixture requires env.readArgs on startup. A correctly prepared target with correct lowering supplies agreeing inputs by construction. Pin the call via that one-shot fault or a private test seam for supplying the candidate lists through the real build path. Exercise both lists, including the ceiling substitution. A second standalone comparison of the lists cannot establish the call happened.

#### Q-05 · major · A source refusal loses the form's location

Step 26:67,83 requires “Each names the exact target and toolchain, and has no location.” Chapter 07:443 requires “`@tool.unavailable`, the whole form, the command-line context, or, for a driver, the target's `name` value”. `crates/vibra-build/src/error.rs:90-131` unconditionally uses an empty span and `tests/it/refusal.rs:46-50` asserts it.

Build a prepared main with `let _ be 1i32 endlet` before `return ExitCode(0u8)`. I got @tool.unavailable, “other literal”, nativeV1 and the toolchain, source None, 0..0. Here the unsupported construct is known, there is no command-line context (Q18), and this is not driver admission. Carry the node origin through preflight and the build error, name the unsupported kind, and split this test and guide row from the three unlocated platform/link codes.

#### Q-06 · major · Build-file errors lose the target and toolchain

Chapter 07:461 says “Native build failures name the exact target and toolchain.” In `crates/vibra-build/src/system.rs:68-90` and `src/error.rs:69-78,118,182-190`, an IO error reports only action, path and OS message. The registry has no dedicated build-file code. That leaves the naming obligation unresolved.

Create a regular file at BuildOptions.work_dir before build_target for the working literal stdout example. Got Windows error 183 creating the directory, diagnostic("@app", triple) = None, no output, and neither target nor toolchain in Display. Also opened the previous exe for read with share_mode(1) and retried the build. Error 32 on removal, diagnostic None, old exe still there. The latter also qualifies “No file remains at the output path after an error” at `pipeline.rs:63,187`. No new executable was written. Preserve context in a structured build failure even without a registered code. Resolve code ownership in the spec before adding one. Document failed cleanup and pin both negative cases.

#### Q-07 · major · The linked test cannot observe a read-only open

Step 27:77, “a refused descriptor starts nothing”, requires “no file is opened”. `crates/vibra-build/tests/it/executable.rs:303-344` snapshots names, contents and modification times. Run `a_refused_descriptor_starts_nothing` as written. Its own admitted control reads the watched file successfully between the very same snapshots, and equality still passes. The absent-directory control does prove precedence over a startup refusal. The observed 1004 and ABI diagnostic are correct. I found no evidence the rejected program actually opened a file.

Pair this with a count of first acquisition/open attempts on the admission path, asserting a positive control and zero on refusal, or narrow the linked row's stated evidence to status, ordering and no changes, with a separate test covering the stronger claim.
Step 23 supplies that separate in-process evidence. I ran `launch::atk_native_admission_before_startup` in `crates/vibra-nexus-bridge/tests/it/launch.rs:568-600`. It held driver constructions, calls and steps at zero on refusal and counted them on admission. That test runs in process with a test driver.

#### Q-08 · major · The architecture test now accepts a production bridge dependency

`crates/vibra-conformance/tests/it/architecture_boundary.rs:219-242,322-324,407-412` says “Only its tests name the bridge, to admit the descriptor of an object.” Step 26 added the bridge to the permitted union of dependency sections for vibra-build. The old allowlist rejected a direct normal dependency. The architecture graph at `architecture.md:447-448` still excludes that normal dependency.

After compiling the conformance integration tests, remove only the [dev-dependencies] header in `crates/vibra-build/Cargo.toml` so the direct bridge dependency becomes normal, then run the same integration test executable with filter architecture_boundary. All 29 still pass. Control removing the dependency itself fails two, including workspace_matches_the_declared_architecture. Restored the manifest after each probe. Today the dependency is correctly test-only. Assert its section with section_dependencies, including renamed and target-specific edges. Add that test edge to the architecture prose at lines 453-459. Lines 437-438 also say “no step after it edits a manifest, the lock file, or the architecture table”, though ddcfb5d9 changed all three.

#### Q-09 · minor · Launch record order is described backwards

`crates/vibra-build/tests/it/object.rs:178-179` says “The record holds the leaves in startup order”. `crates/vibra-host/src/launch_data.rs:84-114,518-524` writes parameter order, then reconstructs a separate plan in startup order. Use I27 above. Shape and record give extra, notes, args. Plan gives args, extra, notes. Correct the comment and pin both orders on one case.

#### Q-10 · minor · The step 26 validation recipe omits the system archive

`docs/roadmap/v0.0.2/m4/steps/26-build-pipeline.md:93-100` builds only the harness before the build tests. `crates/vibra-build/tests/it/linked.rs:39,132-137,264,300` requires both profiles on Windows and panics if either archive is absent. From a fresh target directory the documented two commands leave target/nexus-system unbuilt. Static check of the recipe, not an attempted deletion of an archive. Add the system build line used by step 27:91 and CI.
### Answers and additional evidence

1. **Checked behavior.** Yes, Q-01. I counted two execution functions even for a discarded Str([]) or Bytes([65u8]) after a preceding valid plan. The opposite direction, `let Str(xs) be "abc" endlet`, was refused as “other pattern” with zero functions. Other new positions agreed. The nested case bound `waiting` to the labelled call in I10, evaluated `[waiting waiting]`, then `await waiting` and `ExitCode(await waiting)`. Its labels have defaults, both supplied explicitly. Their effects occur just once at construction. Omission in `[other()]` after `other(x: 5u8)` hit Expr::Default with zero allocations and reference code 0.

   For `guard(extra at)`, extra is an optional directory before args and notes. A failed Option match returned await leaf(2u8), a failed read returned await leaf(3u8), success returned await leaf(1u8). An exit guard accepted 1 only and replaced other results with 17. No tail await while that guard was pending. Absent extra gave 17 with zero file reads, present file gave 1, missing file gave 17. The latter two reads were invocation 5, parent 4. Removing the guard and returning the read from both paths, including `else return do let plan be DirReadText.read(n at) endlet await plan enddo`, produced two tail sites. On the absent branch one executed, file invocation 5, parent 4, origin 479..489, exit 0. Compared complete run documents with the reference at quota one and unbounded on both the stepper and linked harness for these cases.

2. **Indices.** No independent variant index found. `crates/vibra-lower/src/layout.rs:54-65,203-269,366-400` enumerates cases in checked definitions by name for construction, error replies, ok/err, some/none and patterns. The literal zero at `emit.rs:701` belongs to a Wrapper. Bool's scalar order is part of validation. Reversing Option, Result and Bool separately with with_cases failed checked-set construction (InvalidType, `crates/vibra-ir/src/module_set.rs:478-486,534`). Reordering FsError is legal. The existing reversed-error test ran and observed its checked pattern.

3. **Partial refusal.** For the refused forms tested, no newly written artifact and no allocation before preflight passed. Rebuilding over a successful executable with the I32 example removed the executable but retained the earlier, byte-identical work object. Link failure can leave a complete work object, e.g. the absent archive in refusal.rs:143-148. Neither is partial code from a refused form. Q-06 covers an undeletable earlier output. Q-01 is incorrect acceptance.

4. **Static host dispatch.** No checked source call that actually dispatched a package model to the host. `module_set.rs:405-418` looks for any implementation of the interface and otherwise requires a host-bound default. The host-bound test includes narrowing, which lowering refuses. The malformed literal in Q-03 permits a static target plus a nonconforming value in the program, but the value never passes interpreter ingress. The source cases with actual models used model dispatch. No grant bypass observed.

5. **Step 29.** The premise fails for public validated IR (Q-03). I tried the following sources with the model and world given there.

   | Position | Outcome |
   | --- | --- |
   | Direct Envelope(Model(1u8)), module value, anonymous function returning DirReadText, or `fn up(T) takes {x: T} returns r: DirReadText given {T: DirReadText} do return x endfn` | Each had one reachable WidenToInterface, reference 7, no file event. Refused as widening or non-static call. |
   | Model widened by up, then carried through List(DirReadText) and Option(DirReadText) | Same outcome, one widening each. Implicit collection conversion of Model itself failed type.argumentMismatch. |
   | Import @models.fixture.sample from a sibling library. It returns a module value `let stored: DirReadText be Model(1u8) endlet`. Call it, then leave the import in place but read via notes instead. | Called, one reachable widening and code 7 with no read. Uncalled, zero and code 0 with one read. Both currently refuse non-static dispatch, as expected before step 29. |
   | Direct labelled default of DirReadText or default of Envelope containing the model | Both type.notConstant. The default folder at `crates/vibra-types/src/check/callables.rs:123-165` has no interface widening construction. CTFE requires certification (`ctfe.rs:75-81,110-121`), and `contract/fragment.rs:137` excludes WidenToInterface. The checked module value above kept its widening. |
   | Any returned as the interface, or passing Model through unconstrained generic identity into Envelope | type.argumentMismatch. The bounded version above retains widening. |
   | Entry and document values | `crates/vibra-interp/src/host.rs:49-57` admits Grant, Absent or a record of entry arguments. Tried world args containing an interface record or an @value.v2 document. Both failed decode_world. No arbitrary decoded runtime value is furnished as a grant by the binary launch path. |

   For the proposed change, recompute reachable targets and bodies together, preserving the checker's broader flow facts. Include globals and callable bodies. Do not use a source-only premise to prune targets in all validated module sets.

6. **Determinism.** I26 used word0…word191 with bodies `return "word N é"` and distinct let-discard calls before returning ExitCode(0u8). The test compared the whole object bytes, not just decoded data. Same host and toolchain, no cross-platform determinism claim.

7. **Testing the call.** Yes, Q-04. In Q-02 I separately passed only env.readArgs, only fs.readText, both plus io.stdoutText, and neither. The four emitted lists all read back as supplied and all admitted. Only the empty-list object was also linked and executed. Normal build_object passes the sorted union to emit after both checks. All current operation rows have since zero, limiting discrimination of the derived minor.
### Verdicts on gate2-notes and the builders' open points

- **Q26, af7359c8.** Confirmed the ruling in chapter 04 and the implementation agree on the cases I tried. `vibra-types/src/check/declare.rs:839-877` seeds the selected units' modules and follows scope entries including imported modules, types, interfaces, functions and values. The check collects in-scope, non-embedded IDs into a sorted set. `vibra-workspace/src/run.rs:457` carries it into PreparedTarget. `identity/build.rs:149-197` checks the revision, selects matching snapshot records, checks cardinality and still hashes complete dependency units. No reparsing or file acquisition in identity. The I25 chain starts in an unused module of the selected binary. Moving the tree and editing an unimported path dependency distinguished source inclusion from revision and content hash. All 15 build_identity tests passed, including mismatched snapshot or target. This conclusion assumes the prepared parts supplied by prepare_target.
- **24, d07b49bb.** The landed guide at lines 89-94 and POSITIONS at `tests/support/plans.rs:382-406` cover case, wrapper and list. The three committed positions supersede the builder's “No committed test” note. Their combination in I9 passed. A record remains refused with zero functions in the lower unit test. Closures and procedure values are still outside this slice. Confirmed the two changes in 68032796 by diff. The launcher result is named Ended and the SystemDriver scan lists the new launcher path explicitly. I did not independently run the CLI suite.
- **25, 066b5062.** The leaf-name and ENTRY_RECORD rulings agree with chapter 04 and the landed guide, lines 49-56,63. Parameter types alone do not supply binding names. build_object takes the names from shape.leaves, and launch reconstruction checks against the binding plan. Required/optional order and the rejected record are tested. The implementation-anywhere limitation is real even with the imported-but-unused model above. The proposed step 29 rationale needs the boundary in Q-03.
- **26, ddcfb5d9.** The normal descriptor includes startup even when unreachable from any body. Q-02 and Q-04 distinguish the public emission seam from the normal comparison. The defect and bound code mappings agree with 06:1798 and 07:447 and with refusal.rs:188-225. The embedded @toolchain.v2 identifies release 0.0.2, and nativeV1 is the chapter 07 profile. Q-05 and Q-06 cover the outstanding diagnostic problems. The final graph at architecture.md:448 already includes vibra-diagnostics, superseding that part of the builder's note. The “today” column at line 40 and the earlier milestone's native-contract.md:439 describe build_executable, which is no longer the entry. The current pipeline is build_target → build_object → link_object.
- **27, 59215270.** Confirmed test-only changes. I29 confirmed a Windows failure even without the hidden-tools test's marker. The helper prints the reason itself on a host with no native target. CI configuration at .github/workflows/ci.yml:91,117-124 builds both archives and runs the workspace on three OSes. Actual Linux/macOS outcomes and the builder's historical runs are unverified here. Q-07 limits the linked no-open evidence. The harness counters are the additional line allowed by Q7. The copied system executable passed after removal of its work directory. That test leaves the shared runtime archive on disk. Application code 3 in file-missing is from the program and does not indicate an old launcher status.
- **Nine expectations and step 31.** Only aed6fa51 touched the nine case directories after 81b73203, only tail-await. Source and case description now put a tail read in readDirect underneath readOnce. I checked the changed fields below against source and the step 10 derivation in evidence/fix-rebase.md. No expected value was generated for this review. I then ran all nine harness executables at both quotas against their original worlds. All 18 passed differential::compare. Raw decoded equality held in 16. Both required-refused documents matched after changing only “the issuer refused the resource” to “the world holds no directory /missing” in memory. Chapter 06:1510 excludes only this message, and the comparison in `vibra-conformance/src/observation.rs:19-29` clears exactly that field. Step 31 can use the existing comparator.

#### Tail-await fields since gate 1

| Changed field | Independent check and verdict |
| --- | --- |
| revision, line 10 | The changed source changes the snapshot, and slice_fields recomputed sha256:d387f1b810159854a5cca825379fea93c77cc7de67668d735b7ed93a910cdc7d. Agrees. |
| first read origin.start, line 49 | Byte 808 begins the await in readDirect. Agrees. |
| first read origin.end, line 49 | The exact UTF-8 slice `await DirReadText.read(notes at)` has 32 bytes, ending at exclusive 840. Agrees. |
| second read invocation, line 56 | Startup takes 1, entry 2, then readOnce, readDirect and the host take 3,4,5 and 6,7,8 respectively. Agrees with 8. |
| second read parent, line 57 | The second tail-awaiting readDirect is 7 even after its frame is replaced. Agrees. |
| second read origin.start, line 61 | The reused cold plan re-enters the same readDirect and executes the await at byte 808 again. Agrees. |
| second read origin.end, line 61 | The same 32-byte await ends at exclusive 840 again. Agrees. |

### Existing tests checked for lost assertions

- **24.** Compared source.rs, guards.rs, programs.rs, main.rs and the moved support. PROCEDURE_BODY/CALL refusal rows became positives. The bare guard equivalence and two-function tests cover the old guarded/plain pair. The later I32 refusal keeps the first-form check meaningful after AWAIT moved. Both old deep/long rows still expect one slot, with an additional nested-await row. No unaccounted assertion loss found.
- **25.** Checked the irrefutable-match fixture's move from ENTRY_WITH_PARAMETERS refusal to a positive, SUBFORMS growing from 7 to 9, the new later refusal in programs.rs and the host-body item walk. Found the corresponding report entries and positive/negative coverage, including reordered and missing error cases.
- **Q26.** The Q24 test dropped unimported dependency module IDs as required by the new source rule. It still checks both framed library hashes and the exact binary source list. New dependency-import positives and my mixed transitive probe cover the changed distinction.
- **26.** Compared pipeline.rs, refusal.rs, unsupported.rs, linked.rs, codegen admitted/determinism and the architecture table. The removed empty-launch test belonged to the removed no-record path. Actual launch record, table, digest and admission now have positive coverage. The old I32-only build test is explicitly retired in the report. The prepared-target negatives check operation, narrowing and record refusal, with the exact I32 kind still covered in lowering. I also rebuilt over an existing output with that literal. Linux and unsupported-triple cases retain absence assertions. Missing archive now expects LinkFailed, exact path, no executable and a complete work object, as documented. The hand-built programs use emit plus link_object. The new symbol tests change the list and distinguish bad registry data, but miss Q-02 and Q-04. The permitted dependency set lost the normal-edge protection in Q-08.
- **27.** Compared discovery.rs, image.rs, linked.rs, main.rs and refusal.rs. The tool discovery check runs on more hosts, missing-tool detection precedes archive lookup and reasons are visible past output capture. The ABI modifier and shared helpers retain the previous linked checks. Q-07 concerns a new claim. I found no additional removed assertion or expected target-run field sourced from executor output.

## Reviewer P, first part

gpt-6.3-astra (xhigh), detached 59215270ec60879bd3589f95bac05659b41e384e. Windows PowerShell 7, m4-28-a1. This report is in progress.

### Commands and results

- `git rev-parse --show-toplevel`, `git rev-parse HEAD`, `git status --short --branch`, `git log -26 --oneline` all exited 0. Initial worktree clean.
- cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system exited 0.
- cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness exited 0.
- cargo test --locked --offline -p vibra-nexus -p vibra-exec -p vibra-nexus-eval -p vibra-codegen -p vibra-nexus-bridge -p vibra-build exited 0.
- Linked reads-twice System.exe with a decoy project and recipe beside it, the recipe on stdin, VIBRA_RECIPE, VIBRA_PROJECT, NEXUS_RECIPE, VIBRA_LAUNCH_RECORD, VIBRA_MEMORY_LIMIT=0 and trailing --recipe, --project, one, 0. Argument zero empty directory, directory containing a.txt, missing directory exited 3, 0, 1003 respectively.
- Piped the reads-twice world into Harness.exe one 65536 and unbounded 65536. Both exited 0. Get-FileHash of the two stdout files gave 9422C986A09820AAB80A14D5C6FBBD5CC5F3FC15FE96BCCE983BD0CB3C58B983.

### Invariants

| Invariant | New input | Outcome |
|---|---|---|
| I18 | Linked system process with a decoy @fixedPath recipe pointing at the working directory with a.txt through sidecar files, stdin, environment and flags | No override. Only argument zero selected the directory through the embedded @argumentPath. The missing directory still stopped startup. |
| I11 | Linked reads-twice under a 65536-byte budget with both quotas | The one startup read uses @args. The two dispatches use @notes at ordinals 4 and 6 with 64400 and 64336 bytes of room. Same trace with 28 and 0 yields. No second path observed. |
| I23 | Linked system with the same decoys and a nonexistent directory vs a directory with no a.txt | Both fail to supply the file. Startup refusal gives 1003 and one @grant.requiredUnavailable line. The program's own failure gives 3 with no diagnostic. |

## Reviewer P, second part

Claude Opus 5.5 (`claude-opus-5-5`). Commit `59215270ec60879bd3589f95bac05659b41e384e`, detached, worktree `.worktrees/m4-28-a1`, Windows x64, PowerShell 7. This completes `28-p.md`, which is unchanged. Some steps in scope were written by the same model as this reviewer, in other sessions.

Seven findings: 1 blocker, 2 major, 4 minor. I found no checked source program that reaches any of them. The blocker has that severity because the brief counts a broken invariant as one.

### Commands

Every cargo command had `--locked --offline`. "Probe" is a throwaway test, since removed.

| Command | Exit |
| --- | --- |
| `git rev-parse HEAD`, `git status --short` (start and end: clean) | 0 |
| `cargo test -p vibra-nexus-bridge --features harness --test it p28` (the first reviewer's uncommitted probes: bounds, symbol lists) | 0, 2 passed |
| mutation batch 1, 13 mutants; `cargo test -p vibra-nexus -p vibra-nexus-eval -p vibra-codegen -p vibra-nexus-bridge --all-features --no-fail-fast` for each | 7 failed the suite, 6 survived |
| mutation batch 2, 11 mutants, the same packages with `vibra-exec` and `vibra-host` | 11 of 11 failed the suite |
| `cargo test -p vibra-nexus-eval --test it p28` (probes: join, entry indices; then call) | 0; 0 |
| `cargo test -p vibra-nexus-bridge --features harness --test it p28` (probes: operation numbers; then ceiling and step statuses) | 0; 0 |
| `cargo test -p vibra-codegen --test it p28` (probe: imports), 3,000 blocks | stopped by me in the second target after about 10 minutes, unoptimized build; the Windows object was read |
| the same, 150 blocks, both targets | 0 |
| `cargo build -p vibra-nexus-bridge --target-dir target/nexus-system`, and with `--features harness --target-dir target/nexus-harness` | 0, 0 |
| `cargo test -p vibra-build` | 0, 37 passed |
| `cargo test -p vibra-build --no-fail-fast` with the trap numbers swapped in source and the archives not rebuilt | 101, as intended (P-03) |
| `cargo test -p vibra-exec -p vibra-nexus -p vibra-nexus-eval -p vibra-codegen -p vibra-nexus-bridge --all-features --no-fail-fast`, clean tree | 0, 266 passed |
| `cargo test -p vibra-cli --test it only_caller_of_the_system_launch` | 0 |
| `cargo test -p vibra-conformance --test it architecture_boundary` | 0, 29 passed |

Nothing ran on Linux or macOS.

### Invariants

| Invariant | Input tried | Outcome |
| --- | --- | --- |
| I1 | Read each stepper arm beside its routine. Mutants: a larger frame in `nexus_plan`, origin 0 in `nexus_tail_await` and `nexus_trap`, a larger frame in `nexus_global`. | Holds. The first three mutants fail tests. The frame of a module value's initializer is compared by no test (P-05). |
| I2 | A reference that reaches a class-checked use through a join, or through a call that returns its parameter. An entry whose `Option` indices are equal or out of range. A built grant with the verifier's rule removed. | **Broken.** The join and the call are accepted (P-01), and so are the indices (P-04). The sealed-kind rule is held by 4 tests. |
| I4 | Read the kind lists, the stepper's arms and the generator's `Host` arm. The whole suites ran `every_kind_emits_or_is_rejected_by_name` and `every_kind_is_stepped_or_rejected_by_name`. | Holds. No mutant of my own was made for this row. |
| I14 | `grant_index` without its kind check; the broker without the generation check; the broker without the interface check. | Holds. 2, 5 and 1 tests fail. |
| I17 | Eight bridge and host mutants of admission: frame bound, alignment, equal `Option` indices, registry minor, entry environment, block count, a provider with no driver, and (batch 2) the span of a stopped startup. Read the pairwise test of every two facts. | The order, the unbuilt driver and `@tool.unavailable` hold; every mutant fails. What admission does not compare is P-02. |
| I22 | Launcher and harness output of the linked fixture at both quotas; every form the counters line takes; `nexus_trap` with its origin dropped. | Holds. Origins leave as `{sourceId start end}` or `source:start..end`. The numbers on the counters line are invocation ordinals and bytes. The mutant fails 11 tests. |
| I24 | A step that answers 1 without returning, 2 without recording a trap, 4, 5, 99 and `u32::MAX`. | Holds. Each is `@runtime.invalidCheckedProgram`, status 1001. `vibra-codegen/src` emits no Cranelift trap instruction. |
| I30 | A verified function of 65,536 slots with a switch over every block: 3,000 blocks on Windows (5.7 MB object), 150 blocks on both targets. | Holds. The only undefined symbols are `nexus_ret`, `nexus_scalar`, `nexus_switch`, `nexus_trap`. |

**Repeated claims of the first reviewer.** Both hold.

- I11: the linked harness on reads-twice at `one 65536` and `unbounded 65536` exits 0 with the same document, SHA-256 `9422C986…58B983`, the hash in `28-p.md`. Dispatches are ordinals 4 and 6 with 64,400 and 64,336 bytes of room.
- I23: the linked system executable exits 3 with no line for an empty directory, and 1003 with one `@grant.requiredUnavailable` line for a missing one.

### Answers to the questions

#### 1. `unsafe` blocks

No unsound block was found, with one `SAFETY` sentence that is not true of every input (P-07). Verdicts are by reading, with the bounds and misuse runs where named.

| Place in `crates/vibra-nexus-bridge/src` | Step | Invariant given | Verdict |
| --- | --- | --- | --- |
| `admission.rs:300`, `from_raw_parts` | 18 | length within the bound, address non-null and aligned; the rest is the contract of `admit` | Sound. All three checks precede it and were run at and past each bound. |
| `admission.rs:313` | 18 | forwarded to `read` | Sound |
| `admission.rs:354` | 18 | the caller's contract covers every table | Sound |
| `admission.rs:390`, `407`, `432`, `446`, `449`, `468`, `496` | 18 | as above, one table each | Sound |
| `admission.rs:436`, `499`, `607` | 18 | every string a row addresses | Sound: the row comes from a checked slice |
| `admission.rs:603`, `642`, `645` | 18 | as above | Sound |
| `admission.rs:701`, `729` | 18 | forwarded from `constant`, `parameter` | Sound |
| `admission.rs:772` | 18 | fact 1 reads `abi` alone | Sound, given the reference it receives (P-07) |
| `entry.rs:16`, extern static | 23 | defined by the generated object | Sound; the link fails without it |
| `entry.rs:38` | 23 | "the generated object defines `vibra_program` as a read-only `VibraProgram`" | Sound for an object of this ABI; not true of an older layout (P-07) |
| `entry.rs:44`, `49` | 23 | the generator's descriptor and steps | Sound |
| `generated.rs:95`, the step call | 16 | the step follows the contract; the session is unused until it returns | Sound |
| `harness.rs:130`, `253` | 23 | forwarded | Sound |
| `launcher.rs:132`, `212`, `248` | 23 | forwarded | Sound |
| `owned.rs:102` | 18 | every table is a slice that outlives the call; the steps are inert | Sound |
| `routines.rs:345`, list | used by 14, 20, 22 | non-null, aligned, bounded; `count` words readable | Sound. `nexus_host` reads one word first, and the rest only when it equals the operation's count. |
| `routines.rs:373`, session cast | used by 14, 20, 22 | the handle the dispatcher passed | Sound |
| `routines.rs:518`, `541`, `580`, `808`, `925`, exported routines | 14, 20, 22 | the module's contract | Sound. No new block in `src`, as their reports say. |

#### 2. A host operation without an installed grant

No path found. `token_of` takes only an object of the sealed kind. The verifier and the store both refuse to build one. The broker then checks the context, the slot, the generation and the interface. Each protection I removed made a test fail. P-02 is the neighbouring gap: a program that holds a proper grant can use it outside the ceiling its own descriptor states.

#### 4. Malformed descriptors

- Null and misaligned addresses are refused, as is every length one past its bound. Lengths at the bound pass that check. Overlapping text tables are admitted, and harmless because admission copies them.
- Permuted parameters are refused at the entry's shape.
- `some = u32::MAX` is admitted (P-04).
- These disagreements pass both `admit` and `startup::admit` (P-02):
  - the symbol list against the startup operations;
  - the symbol list against the operations of the body;
  - the record's row and ceiling against the operations of the body.

#### 5. Numbers that cross as positions

- **Host operations: a wrong number cannot run another operation.** All 17 operations map one to one to interfaces, and the broker compares them. Over a real broker with a `DirReadText` grant, I called numbers 0 to 15. Only 7 read the file. 6 and 8, which have the same arguments and reply shape, ended in `InvalidHostValue`; all others ended in `InvalidCheckedProgram`. None made a driver call.
- **Intrinsics: only by luck of arity.** The two rows take one and two operands, so a swap traps today. Two rows of one arity would be confused silently.
- **Trap numbers: not protected.** See P-03, which shows an object reporting the wrong trap.

#### 6. Full, empty, or wrong-class operands

- The bridge is stricter than the stepper in one way: `nexus_intrinsic` and `nexus_host` refuse a full destination. A verified program cannot reach it, since `write` in the verifier accepts only an empty slot.
- With a full destination and a bad grant together, the two name different traps. That is also unreachable from a verified program.
- A wrong class **is** reachable from a verified program, through P-01. By reading, both executors then do the same, since both call `Context::branch`, `switch` or `scalar_op`. I ran it on the stepper only.

### Findings

#### P-01 · blocker · The verifier loses a value's class at a join and through a call

- **Where:** `crates/vibra-exec/src/verify.rs:323-332` (`SlotInfo::join`) and `:905-940` (`require_class`). The lines came with step 10 (`aed6fa51`).
- **Breaks:** verify.rs:32-34, "their observed classes union at the join, so a class mismatch along any reaching path is rejected", and V4, every operand and selector "agrees with the cell class required of it across copies, moves, transfers, and control-flow joins". I2.
- **Input:** `f(p flag)`: one arm copies `p` to slot 2, the other writes an `I64` there, and the join branches on slot 2. The caller passes a tuple for `p`.
- **Seen:**

| Use of slot 2 | Directly on `p` | After the join |
| --- | --- | --- |
| `Branch` | `ClassMismatch { expected: IntScalar, found: Ref }` | `Ok(())`, runs, returns 4 |
| `Switch` | the same | `Ok(())`, runs, returns 4 |
| `I64Add` | `ClassMismatch { expected: Scalar(I64), found: Ref }` | `Ok(())`, runs, returns 4 |

- **A second way in:** `main` passes a tuple to `fn id(p) return p` and branches on the result. `verify` answers `Ok(())`, and it runs.
- **Cause:** the join keeps a parameter only when both sides name the same one. A result that is a passed-through parameter adds no class to `return_mask`.
- **Reach:** needs a wrong lowering. No memory is at risk: the bits of the reference are read as a number.
- **Fix:** keep the set of parameters a slot may hold, unite it at a join, and narrow every member in `require_class`. Record which parameters a function returns, and give a direct call's result the classes of those arguments. Add both programs to the rejected cases. Otherwise, state the limit in V4 and in I2.

#### P-02 · major · Admission does not hold the symbol list or the ceiling to the program

- **Where:** `crates/vibra-nexus-bridge/src/admission.rs:596-615` (`registry`); `crates/vibra-nexus-bridge/src/routines.rs:580` (`nexus_host`).
- **Relation to Q-02:** Q-02 is the generator's half of the symbol list. This is the runtime's half, and adds the ceiling.
- **Breaks:**
  - `crates/vibra-codegen/src/descriptor.rs:26`, "The generator writes it verbatim: admission, not the generator, holds the bytes to each other and to the program."
  - 06 Registry versioning, "The symbols a build requires are the host operations of the members reachable from its entry and those its startup plan performs."
  - 03:372, "A binary target's `effects` list is its static admission ceiling".
- **Input:** the fixture `two_requests`, which reads the arguments at startup and then performs `env.readArgs` and `fs.readText`.
- **Seen:**
  - Symbol lists `[]`, `["fs.readText"]` and `["env.readArgs" "fs.readText"]` are all admitted and run alike.
  - A launch record whose row and ceiling are `{EnvReadArgs}` is admitted. The program performs `fs.readText` and returns 5.
  - An empty ceiling is refused, but only for the startup read.
- **Consequence:** the registry check protects an older runtime only if the producer's list is right, and nothing in the runtime notices when it is not. It is not an authority bypass: each call still needs its grant.
- **Fix:** at admission, require the list to contain `plan.startup_operations()`, and each listed operation's interface to be within the record's ceiling. In `nexus_host`, refuse an operation the list lacks. Otherwise, correct the sentence in `descriptor.rs`.

#### P-03 · major · No test ties the numbers of the boundary to the ABI version

- **Where:** `crates/vibra-nexus-bridge/src/abi.rs` (trap numbers, constant kinds, statuses); `crates/vibra-nexus/src/lib.rs:47-53`; `crates/vibra-build/src/link.rs:71-91` (`archive`).
- **Breaks:** lib.rs:50-52, "it changes with any change to a transfer, a layout, or a status code, and a program built for another version is refused by `admit`."
- **Input 1:** swap the two trap numbers, the `str` and atom constant kinds, or the trap and exhausted statuses. In each case all tests of the four crates pass.
- **Input 2:** swap the trap numbers in source and run `cargo test -p vibra-build` without rebuilding the archives. The object links, is admitted, and reports `@runtime.invalidCheckedProgram` where the program traps with the other code.
- **Seen by:** one linked test, and only because the archive was stale. With fresh archives both sides take the numbers from the same source, so by reading nothing fails and a change can land without a raised version. I did not run `vibra-build` with the swap and fresh archives.
- **Fix:** one test with a literal table of every number, the two position lists, and the `ABI_VERSION` they belong to, so that a change of one forces a change of the other. Giving the archive a digest of that table, checked as part of fact 1, would also cover a stale archive.

#### P-04 · minor · An entry's `Option` indices are checked late and only in part

- **Where:** `crates/vibra-exec/src/verify.rs:398-404`; `crates/vibra-nexus-bridge/src/admission.rs:732`.
- **Breaks:** `crates/vibra-exec/src/lib.rs:661-662`, "the variant indices of `some` and of `none`, in that order, in the checked `Option`."
- **Input:** `verify` accepts `(5, 5)`, `(0, 0)` and `(u32::MAX, 7)`. Admission refuses equal indices and accepts `some = u32::MAX`.
- **Consequence:** the stepper would run a verified program with `(5, 5)`, while its executable is refused at admission. The refusal of an emitted one is by reading; the two checks were run separately.
- **Fix:** accept only `(0, 1)` and `(1, 0)` in both places, as the verifier already does for the indices of a host reply.

#### P-05 · minor · Three properties of the runtime have no test

Each mutant below passed every test of the four crates.

| Mutant | Sentence |
| --- | --- |
| `routines.rs`, `nexus_global` gives the initializer one slot more | `architecture.md`, I1: both executors perform each instruction through one context method, so on the same arguments |
| `generated.rs:82`, the dispatcher does not bound `resume` | bridge `lib.rs:132-134`, "the dispatcher checks the `resume` it reads from the context the same way; otherwise the toolchain defect is recorded" |
| `launcher.rs:41`, `SYSTEM_MEMORY_LIMIT` is 255 MiB | none found in `docs/spec`; the value is stated only in code |

The second is defence in depth: every routine already checks the block. **Fix:** compare the peak size of a module value's read on both executors, call the dispatcher with a `resume` set past the blocks, and pin the limit if it is meant to be a contract.

#### P-06 · minor · The contract of `nexus_switch` names the wrong bound

- **Where:** `crates/vibra-nexus-bridge/src/routines.rs:966-967`, from the first bridge commit (`cd738db2`), not from these steps.
- **Sentence:** "`targets` is read like an operand list, with `count` bounded by the running frame."
- **Fact:** the code bounds it by `MAX_SWITCH_TARGETS` (line 977).
- **Fix:** name that constant.

#### P-07 · minor · The launcher forms a 192-byte reference before it knows the layout

- **Where:** `crates/vibra-nexus-bridge/src/entry.rs:35-38`.
- **Sentence:** "the generated object defines `vibra_program` as a read-only `VibraProgram` that lives as long as the process".
- **Fact:** it is not true of an object of the old 96-byte layout, which is the case fact 1 exists to refuse. Only `abi` is read, so I saw no failure. Not run with a real old object; the existing test copies one into a 192-byte buffer.
- **Fix:** read `abi` through `&raw const vibra_program` first, and form the reference only when it matches.

### Verdicts on the notes

| Note | Verdict |
| --- | --- |
| 12.1 | Holds. A wrong type of the right class traps on both sides. |
| 12.2 | Holds; tested on the verifier, the stepper and the generator. |
| 12.3 | Holds, by reading. |
| 12.4 | Holds. |
| 12.5 | Confirmed by reading `scan.rs`: the second line of a multi-line attribute stops the search. It fails safe, with a false report and never a miss. |
| 12.6 | Holds. |
| 12.7 | Accept. The sentence is still tested by row; rejection by kind is untested until a kind is added. |
| 14.1 | Superseded; the version is 5. |
| 14.2 | Confirmed, and unreachable from a verified program. The same check in `nexus_host` is held by a test. |
| 14.3, 14.4 | Hold, by reading. |
| 14.5 | Holds; the positions are pinned by a literal list, but not tied to the ABI version (P-03). |
| 14.6 | No assertion lost. |
| 15.1 | Holds; the linked fixtures end with the code in the wrapper. |
| 15.2 | Holds; removing either protection fails tests. |
| 15.3 | Holds. |
| 15.4 | Superseded by step 17: `Run` records the first invocation. |
| 15.5 | Not checked here; the lowering is step 24's. |
| 15.6, 15.7, 15.8 | Hold, by reading. |
| 15.9 | No assertion lost. |
| 16.1 | Superseded by fact 8, which is tested. |
| 16.2 | Superseded by step 23. A false `STATUS_DONE` is 1001, run here. |
| 16.3, 16.4 | Hold. |
| 18.1 | Holds. |
| 18.2 | Holds, with a row of its own. |
| 18.3 | Superseded; the version is 5. |
| 18.4 | Superseded by step 26; the pipeline writes the record. |
| 18.5 | Accept. The raw image is admitted by the linked tests since step 27. |
| 18.6 | Confirmed; P-07. |
| 18.7 | Bounds run at and one past: 65,536 rows and 16 MiB pass, one more is refused. |
| 18.8 | Holds. |
| 18.9 | No assertion lost. |
| 20.1 | Accept; the routines have no parameter that could express them. |
| 20.2 | No longer true: the linked cases of the slice execute generated plans. |
| 22 | Holds. The third list is compared with the verifier's and with a literal. `context_of` is gone. |
| 23, failed release | The behaviour is tested; the wording is with Hannah. |
| 23, span of a refusal | Holds, seen in the ceiling probe. |
| 23, `MAX_WORLD` | Accept; it is in the harness only, and tested. |
| 23, `archive()` | Confirmed, and the cause of the second half of P-03. |
| 23, CI | Confirmed: `.github/workflows/ci.yml:117,120` build both archives. |
| `68032796` | Accept. A rename, and one named constructor added to a closed list. No assertion removed; both scans pass. |

### Existing tests checked for lost assertions

I read every removed assertion in the test diffs of the nine commits. None is lost without a replacement or a row in its report.

| Step | What went | What holds it now |
| --- | --- | --- |
| 12 `c2ce09ec` | `a_kind_outside_the_stepped_list_is_rejected_by_name` | refusal by row; declared in the report |
| 14 `23b75b1b` | `Unsupported("Intrinsic")`; one form of the trap-site scan | refusal by row symbol; a stricter scan |
| 15 `32fb4b08` | `RootTakesOperands` for an entry with a parameter; fixed function and block of each case | `EntryParamCount`, and the old error for an environment and an initializer; a stated place for each case |
| 16 `f9d171e5` | direct `start` and `run` in `misuse.rs` | the same measurements through `Run` |
| 18 `4a613ee4` | `Malformed` variants; origin rows; the exit by error flag; leaf names absent from the whole object | the same inputs by fact with value found and wanted; the decoded table; the flag's removal; leaf names absent from the code |
| 20 `d3684fa7` | none | |
| 22 `68634661` | the empty symbol list of every object | the list of each program |
| 23 `1e0d02ff` | `dump.rs`; the old exit codes; `launch_without_host` | the code they tested is gone; the status table, the line of each ending, and both profiles for every refusal |
| `68032796` | none | |

### Looked for and not found

- A forged, stale or foreign grant that reaches a driver.
- An unsound `unsafe` block.
- A panic across the boundary in the misuse and bounds runs.
- A libcall or other foreign symbol in generated code.
- A difference between the two quotas.

### Left open

- `unverified`: whether a correct lowering can ever produce the shape of P-01. Typed programs should not, but I ran no search over the lowering.
- `unverified`: the generated-code half of P-01. It was read, not linked and run.
- Compiling the 3,000-block function took minutes for each target in an unoptimized build. I did not measure it or look for the cause.
