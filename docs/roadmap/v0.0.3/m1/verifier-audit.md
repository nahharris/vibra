# Verifier audit

**No finding is open.** Steps 79, 80 and 81 of M1 closed the audit's
[findings](#findings), and M2 step 18 compared every row below with the code
again. This is the audit of ABI 28, root frame v4, for all three targets, against [06 Native execution](../../../spec/06-runtime.md#native-execution).
It adds no execution semantics.

## How to read the tables

[verify.rs](../../../../crates/vibra-exec/src/verify.rs) constructs an immutable
`Verified` borrow only after checking the entire program. The generator's
[emit_with_listing](../../../../crates/vibra-codegen/src/emit.rs) and the
[stepper's from_verified](../../../../crates/vibra-nexus-eval/src/lib.rs)
separately refuse unsupported kinds and intrinsic rows before execution.
The generator also checks required host symbols. Verification alone does
not establish availability, ABI identity, policy, or successful execution.

Each consumer pair below gives the suffix of the generator's `nexus_`
routine in [function.rs](../../../../crates/vibra-codegen/src/function.rs)
and the stepper's context method in [lib.rs](../../../../crates/vibra-nexus-eval/src/lib.rs).
Read these as the corresponding arms of `inst` or `terminator`
(`CALLS` and `METHODS`). Both forward the operands without repeating the
data-flow analysis. Generation still checks label resolution, list length
conversion and switch size. The stepper still looks up functions and blocks.
The [bridge](../../../../crates/vibra-nexus-bridge/src/routines.rs) checks
pointers, counts and dynamic values independently.

Every instruction row inherits V3 (all named slots in range), V6 (read
full, write empty on every path), and V5 for consumed lists (distinct slots,
emptied before writing). Borrowing permits repeats. A drop empties even an
unknown slot. At joins, disagreement on occupancy prevents reads and writes.
Full paths unite class possibilities. V4 propagates use constraints and
return classes to a fixed point through parameters, copies, moves, direct
calls, tails, globals and one level of plan answers.

The last column indexes [inst_kinds.rs](../../../../crates/vibra-exec/tests/it/inst_kinds.rs).
I, T, P, W, H, E, D, S, M and F mean respectively `instruction_cases`,
`terminator_cases`, `plan_cases`, `world_cases`, `host_cases`,
`entry_param_cases`, `type_cases`, `select_cases`, `implementation_cases`
and `frame_bound_cases`.
`the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule`
compares exact errors and locations with [RULES](../../../../crates/vibra-exec/src/kinds.rs)
in both directions. The example in each row identifies one rejection.
`every_verify_error_kind_has_a_rejected_program` in kinds.rs additionally
covers program-wide errors.

## Program and frame

| Guarantee and rule | Consumer reliance | Malformed witness in exec tests/it |
|---|---|---|
| V1 verify requires functions, existing entry without environment and nullary globals without environment | emit function table and stepper root/start and global initialization can start those frames | main.rs `v1_roots_exist_and_take_only_the_entry_parameters`, absent root or initializer with operands |
| V2 verify checks nonempty blocks, entry slots ≤ slots ≤ MAX_SLOTS before allocating summaries. Checker::check reaches all blocks from 0 | translate dispatch and stepper run enter block zero, frame includes parameters and environment | main.rs `v2_a_function_has_reachable_blocks_and_a_frame_for_its_operands`, dead block or small frame, and `a_frame_larger_than_the_bound_is_rejected_without_allocating_it` |
| V4 require_flow rejects any observed conflicting class across calls and joins | both scalar operations and selectors read bits, direct calls forward arguments | classes.rs `every_parameter_that_reaches_a_join_is_held_to_its_use`, `an_answered_parameter_has_the_class_of_its_argument` |
| V5 consume and V6 read/write, including loop back edges | both executors transfer ownership once, never overwrite a live slot | main.rs `v5_a_consumed_operand_is_named_once`, `v6_paths_that_disagree_leave_a_slot_unusable_until_it_is_dropped`, `v6_a_loop_reaches_a_fixed_point` |

## Instructions and transfers

| Kind | Additional rule and guarantee | Generator / stepper | Rejected program |
|---|---|---|---|
| Scalar | V4 declared scalar class | scalar / scalar | I WriteOfFull |
| Constant | V3 pool index exists, V4 object | constant / constant_text or constant_bytes | I UnknownConstant |
| Reduce | unit operation, no operands or destination | reduce / reduce | no local malformed encoding, V2 still rejects unreachable block |
| Copy | V4 preserve source and class | copy / copy | I ReadOfEmpty |
| Move | V4 preserve class, consume source | move / move_slot | I ReadOfEmpty |
| Drop | V3 slot exists, no fullness precondition | drop / drop_slot | I UnknownSlot |
| Op | V4 two borrowed scalars per operand_classes, result_class | op / scalar_op | I ClassMismatch |
| Intrinsic | V2 argument count fits frame, V3 registered symbol and origin (NONE allowed), V4 row signature below | intrinsic / intrinsic | I UnknownIntrinsic, UnknownOrigin, F FrameTooSmall |
| Build | V4 unsealed kind, wrapper one cell, interface two with descriptor second, consume cells | build / build | I SealedKindBuilt, Arity, ClassMismatch, ConsumedTwice |
| Cell | V4 object, index checked dynamically, unknown answer | cell / cell | I ClassMismatch |
| Variant | V4 object to I32 | variant / variant_of | I ClassMismatch |
| Function | V3 existing function, V4 requires environment, consume captures | function / make_function | I FunctionValueWithoutEnvironment |
| Plan | V4 direct call checks on captures, destination free even before consumption | plan / plan | P DirectCallNeedsEnvironment, WriteOfFull |
| Type | VT2 existing node with arity zero gives descriptor | type / type_descriptor | I OpenType |
| Instantiate | V2 argument count fits frame, VT3 existing node, exactly its arity in borrowed descriptors, produces descriptor | instantiate / instantiate | I TypeArity, F FrameTooSmall |
| Select | V2 argument count fits frame, VS interface exists, argument count agrees, descriptors including receiver, member present throughout or valid choice, yields object or descriptor respectively | select / select | S MissingMember, UnknownChoice, F FrameTooSmall |
| Sealed | V4 object to I32 | sealed / sealed_of | I ClassMismatch |
| Jump | V3 target exists | label / run next block | T UnknownBlock |
| Branch | V3 both targets, V4 integer selector | branch / branch | T ClassMismatch |
| Switch | V3 every target including default, V4 integer selector | switch / switch | T UnknownBlock |
| Call | V3 resume, V4 direct target without environment and exact arguments, indirect reference disjoint from consumed arguments, V3 origin of an indirect call exists or NONE | call or call_value / call or call_value | T Arity, ConsumedTwice, UnknownOrigin |
| TailCall | same callee checks and origin, forwards result summary without resume | tail_call or tail_call_value / tail_call or tail_call_value | T DirectCallNeedsEnvironment, UnknownOrigin |
| TestWorld | V2 argument count fits frame, V3 resume, V4 constructor takes none, members borrow receiver and labelled references, object result | world / world_member | W Arity, ClassMismatch, F FrameTooSmall |
| Host | V2 argument count fits frame, V3 resume, V4 grant reference, arguments and result shape below | host / host | H FrameTooSmall, InvalidReplyShape |
| Global | V3 initializer index and resume, V4 initializer answer | global / global | T UnknownGlobal |
| Return | V6 full result consumed, V4 contributes to summary | ret / ret | T ReadOfEmpty |
| Trap | V3 origin exists or NONE | trap / trap | T UnknownOrigin |
| EntryParams | V1 entry count and optional indices permutation of 0,1. V4 entry references | descriptor entry metadata / entry_params | E InvalidOptionIndices |
| Await | V3 origin and non-tail resume, V4 borrowed plan, zero extra operands | await or tail_await / await_plan or tail_await | P Arity, ClassMismatch |
| Types | VT1 check_table verifies unique canonical heads and nodes, prior components, head and component counts, depth and parameter limits before function analysis | descriptor tables / type_table | D ForwardTypeComponent, DuplicateType, TypeTooDeep |
| Implementations | VI1 check_implementations checks scope, keys fix binders, consistent interface counts, sorted distinct members, existing environment entries with consistent member arity | descriptor tables / implementation_table | M UnfixedBinder, ImplementationShape, MemberSignature |

**Limits of V4.** Object contents, closure answers and nested await results
can carry no observed class. The verifier then has no conflicting evidence.
Runtime checks guard references, object access, plans and indirect arity.
Scalar bits, branch and switch in that situation rely on typed lowering.
See classes.rs `a_projected_cell_is_accepted_where_an_integer_scalar_is_required`
and `a_cell_read_requires_an_object_and_leaves_the_index_to_the_runtime`.
Neither structural equality of operand types nor the source-level meaning
of a tag follows from a cell class.

## Registry coverage

The following tables expand by type and operation, one signature for
each combination shown. They inherit the consumer and failure columns
of Op, Intrinsic, Host or TestWorld above. R means reference, O means
non-plan object, W means I32, L means I64. T denotes the scalar class of
the named number (W through 32-bit integers, L for 64-bit integers, F32
or F64 for floats). Each listed output is the class the verifier records.

**Op.** V4 in Checker::inst, generator op_code and stepper scalar_op.
I64Add and I64Sub take L,L to L, I64Eq and I64LtS take L,L to W.
For each signed and unsigned width 8, 16, 32, 64, Int Add, Sub, Mul,
Div and Rem take T,T to T, ShiftLeft and ShiftRight take T,W to T,
Equal and Less take T,T to W. I tests wrong count and scalar class.

**Intrinsic.** V3/V4 in Checker::inst and intrinsic_rule, generator
row_number and stepper intrinsic. For *every* [INTRINSIC_ROWS](../../../../crates/vibra-exec/src/lib.rs)
entry, [intrinsic.rs](../../../../crates/vibra-exec/tests/it/intrinsic.rs)
`atk_native_verify_intrinsic` substitutes an unknown row, removes and adds
an operand, and exercises slot and class failures against independent
`owed` signatures. `the_result_of_a_row_has_the_class_of_its_rule` checks
the answer. A registered symbol outside this list gets origin and occupancy
checks only, witnessed by `a_registered_row_without_a_rule_is_checked_for_occupancy_only`.
Both support scans must refuse it before dispatch.

| Rows | Inputs → output |
|---|---|
| fs.validNames | R → W |
| assert.true, assert.false | W → W |
| assert.equal | two values excluding descriptors and plans → W |
| All eight integers add, sub, mul, plus both floats add, sub, mul, div | T,T → T |
| Signed integers and floats neg | T → T |
| Integers shiftLeft, shiftRight | T,W → T |
| All numbers equal (including the earlier u8.equal slot) | T,T → W |
| Integers compare, floats compareTotal | T,T → O |
| Integers addChecked, subChecked, mulChecked, divChecked, remChecked | T,T → O |
| Signed integers negChecked | T → O |
| Integers shiftLeftChecked, shiftRightChecked | T,W → O |
| Every ordered pair of distinct integer types (56 conversions) | source T → target class if target range contains source range, otherwise O |
| All numbers toStr, parse | T → O, O → O respectively |
| char.toU32, char.fromU32 | W → W, W → O respectively |
| bytes.equal, str.equal | O,O → W |
| list.length, bytes.length, str.length | O → L |
| list.append | O,element (plan allowed, descriptor excluded) → O |
| list.concat, bytes.concat, str.concat, grant.limit, grant.restrict, grant.sub | O,O → O |
| list.slice, bytes.slice, str.slice | O,L,L → O |
| bytes.fromList, bytes.toList, dict.entries, list.next, dict.next, str.toChars, str.fromChars, str.toUtf8, str.fromUtf8 | O → O |

**Host.** Checker::host borrows R for the grant separately, then the
arguments below. Each result is O. Result indices permute 0 and 1. The
error cases have exactly the registered names and a permutation of their
indices. Generator operation_number and shape_words and stepper host
forward the row and shape. `every_host_row_requires_its_reply_shape_and_arity`
removes a case and adds an argument independently for every row. H checks
wrong grant and argument classes and malformed permutations.

| HostOp symbols | Arguments | Error family |
|---|---|---|
| io.stdinText, io.stdinBytes | L | Io |
| io.stdoutText, io.stdoutBytes, io.stderrText, io.stderrBytes | R | Io |
| fs.readFile, fs.readText, fs.readEntries, fs.metadataStat | R | Fs |
| fs.writeFile, fs.writeText | R,R | Fs |
| env.readVar | R | Env |
| env.readArgs | none | Env |
| time.nowWall, time.nowMonotonic | none | Time |
| random.generateBytes | L | Random |

**TestWorld.** Checker::block takes no arguments for construction.
testWorld.directory and streams take R,R, environment R,R,R, and clocks,
random and output R each, counting the receiver. Each answers O.
`every_world_row_requires_the_receiver_and_labelled_arguments` removes
one argument per member. W substitutes a scalar for the receiver.

## What the generator rests on

[emit_with_listing](../../../../crates/vibra-codegen/src/emit.rs) takes a
`Verified` and nothing else, so no program reaches it unverified. Memory safety
does not rest on the verifier. A step function loads and stores through no value
of the program and calls no other step. It calls routines, compares and shifts
integers, and jumps. Each place that relies on a rule, and what stands behind it
when the rule is wrong:

| Place in the generator | Relies on | When the rule is wrong |
| --- | --- | --- |
| `Translator::label` in [function.rs](../../../../crates/vibra-codegen/src/function.rs), every jump, branch, switch and resume | V3, the block exists | `EmitError::Contract`, no object |
| the arm of `Inst::Op` | V4, exactly two operands | `EmitError::Contract` |
| `shape_words`, `operation_number` | V3 and V4, a registered row and a whole reply shape | `EmitError::Contract` |
| `Imports::get`, the arity of each call of a routine | the table `ROUTINES`, not the verifier | `EmitError::Contract` |
| the immediates of slots, constants, functions, globals, types and origins | V2, V3 | the generator does not look again: the bridge checks each at the call and answers the defect trap ([what each routine checks](bridge-audit.md#what-each-routine-checks)) |
| the entry of a step, `br_table` on the resume block | the dispatcher passes a block below the count | the default target of the table calls `nexus_trap` with the defect |
| the selector of a branch or a switch, the bits of a scalar | V4, and typed lowering where V4 has no evidence (*Limits of V4*) | a wrong value or a wrong arm, never a wild access: a branch goes to one of its two labels, and a switch through `nexus_switch` to a block of the function |
| the frame of a step | V2, `MAX_SLOTS`. The slots are in the runtime, and the native frame holds none | nothing: the native frame does not grow with the slots |

The generator decides three things by itself, since the verifier says nothing of
them: that it has every kind and every row (`refuse_unsupported`,
`refuse_unlisted`), that a switch has at most `MAX_SWITCH_TARGETS` targets, and
that the descriptor stays within the limits of admission (`limit`, `decodable`).
In [the generator's tests](../../../../crates/vibra-codegen/tests/it),
`every_kind_emits_or_is_rejected_by_name`,
`every_arm_calls_exactly_the_routines_the_table_lists_for_its_kind` and
`no_generated_function_calls_another_generated_function` hold the table.
No test reaches an `EmitError::Contract`: a verified program has none, and an
unverified one cannot be passed.

## What arm64 changes

One generator serves the three targets, and the program verified is the same. The
guarantees above name no target. What differs in the object of
`aarch64-apple-darwin`:

- **Calls.** All arguments are in `x0` to `x7`. Windows passes up to four on the
  stack and Linux up to two. `every_signature_is_of_apples_convention_and_has_wide_integers`.
- **Addresses.** A routine or a list is loaded through the global offset table by
  a pair, `adrp` and `ldr`, where x86-64 has one relocation. The page is 4 KiB in
  the instruction whatever the system's page is, so 16 KiB pages change nothing.
  `each_relocation_is_at_the_instruction_or_the_pointer_it_is_for`.
- **Frames.** Each step saves the frame pointer and the return address, because it
  makes calls. Cranelift cannot emit a stack probe there
  (`enable_probestack` is off for all targets), so a frame must stay below the
  guard page. `the_native_frame_of_a_step_is_smaller_than_a_guard_page`.
- **Switches.** The jump table lies in the text section and is read relative to
  the instruction. It holds the blocks of the one function, so its default covers
  every other value, as on x86-64.
- **Memory order.** The generator emits no atomic instruction and no fence, and
  needs none: a step and its routines run on one thread.
- **Instruction memory.** The code is loaded by the system from a signed file and
  is never written, so nothing flushes an instruction cache. The signature is an
  [assumption](../m2/driver-audit.md#assumptions).

## Findings

* **Closed by 79, missing rule: 24 Instantiate, 30 Select, 46 TestWorld, and
  the slice rows of Intrinsic (34 list.slice, 36 str.slice, 37 bytes.slice).**
  A borrowed list can repeat a slot, so its length is not bounded by the
  slots it names, and V2 bounded only the list of Host. The bridge refuses a
  list longer than the frame (`Session::operands` in routines.rs) and the
  stepper does not check, so the two could disagree on a program the verifier
  accepted. V2 now holds the borrowed list of all five kinds to the frame
  through one function, `fits_frame` in verify.rs, before the arity of the
  list. Consumed lists name distinct full slots and need no bound.
  `frame_bound_probes` in inst_kinds.rs builds the four reproductions, with
  one program for each slice row: three operands on a two-slot frame.
  `every_borrowed_operand_list_is_bounded_by_the_frame` refuses each with
  FrameTooSmall in block 0 of `main` and accepts each with three slots, and
  the exhaustive matrix holds them as `frame_bound_cases`. The lowering
  gives every operand and descriptor its own slot, so no lowered program
  reaches the rule.
* **Closed here.** RULES omitted Build/ClassMismatch (interface descriptor)
  and Host/FrameTooSmall. Both now have exact location witnesses in the
  exhaustive matrix. Host and world tests now mutate every registry row.
* **08, 36 and 63, source positions and residual patterns.** The checked
  MatchArm carries pattern and body only. A refusal of an arm uses the
  match origin, let uses the pattern site. No source-reachable residual
  was identified after packed patterns landed. Keep the defensive
  `other pattern` refusal for constructed IR (lower/lib.rs
  `atk_native_refused_before_lowering` constructs a Void literal pattern).
  The form has no inventory row: `DEFENSIVE` in coverage/gaps.rs names this
  witness ([82](evidence/82-residual-gaps.md)). Refer arm origins to 08 if a
  source refusal returns. No new position is inferred from the body.
* **Closed by [81](evidence/81-constants.md), 27 with 37.** The checker
  used to reject an omitted default of `Bytes([1u8])` with
  RuntimeInvalidCheckedProgram. Under [02](../../../spec/02-type-system.md#constant-expressions-and-constant-patterns)
  this construction is constant. In types/check/callables.rs, `fold` now
  packs byte and character lists for both defaults and the error that
  `consequence` checks. In types/check/expr/patterns.rs, `expand_level`
  compares packed contents through `literal_key`. Native patterns use
  the same byte equality as a direct comparison.
* **Closed by [80](evidence/80-assertion-values.md), 45 with 26: an assertion as a function value.**
  The four probes now cover the call span of `assert.true`, unequal
  records at a closed and an open type, and equal records at an open type.
  The wrapper applies the row at the indirect call and packs equality
  operands with the captured descriptor, as required by
  [04 assertions](../../../spec/04-programs-and-packages.md#assertions).
* **Already promoted.** Step 39 (9f50ba7f) moved
  V2-GRANT-test-directory-conflict and its -computed variant, step 48
  (a5a7efd4) moved V2-RUNTIME-invocation-gaps. Both stepper and Windows
  columns already read matched. Keep the M2 columns pending.

## Verification

The evidence of M2 is in [18](../m2/evidence/18-audits.md). That of M1, on
`m1/66-verifier-audit`, tested at f2d16f12e3b65c1ab085859da0aac504b6becdf7 over base
cf596384, which was the tip of origin/v0.0.3/m1 at the merge. Windows
x86_64-pc-windows-msvc, Rust 1.96.1, ABI 27, root frame v4. The commit
that adds this section and the logs changes no code.

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features --target-dir target/linux-lint
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
~~~

All exited 0. Both archives built. The seven affected crates had 961 tests
passed, none failed and one ignored. The corpus had 1,915 passed and none
failed, unknown or unavailable. The interpreter matched 513, the stepper
and Windows native 512 each with one unavailable each and none pending or
failed. [Raw logs](evidence/66-logs.zip) include the source and output of
the assertion probes, which fail as the finding describes. Temporary tests
ran the frame-bound and Bytes probes and were removed. No inventory cell
or conformance case changed. Linux and macOS execution remain with M2.
