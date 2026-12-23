# 66 · Verifier audit

**Qualification held.** The borrowed operand lists of four instruction
kinds pass verification but can exceed the native bridge's frame bound,
and two source defects are open. See [findings](#findings). This is an exit
audit of ABI 27, root frame v4, against [06 Native execution](../../../spec/06-runtime.md#native-execution).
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
I, T, P, W, H, E, D, S and M mean respectively `instruction_cases`,
`terminator_cases`, `plan_cases`, `world_cases`, `host_cases`,
`entry_param_cases`, `type_cases`, `select_cases` and `implementation_cases`.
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
| Intrinsic | V3 registered symbol and origin (NONE allowed), V4 row signature below. No frame bound on the list, see Findings | intrinsic / intrinsic | I UnknownIntrinsic, UnknownOrigin |
| Build | V4 unsealed kind, wrapper one cell, interface two with descriptor second, consume cells | build / build | I SealedKindBuilt, Arity, ClassMismatch, ConsumedTwice |
| Cell | V4 object, index checked dynamically, unknown answer | cell / cell | I ClassMismatch |
| Variant | V4 object to I32 | variant / variant_of | I ClassMismatch |
| Function | V3 existing function, V4 requires environment, consume captures | function / make_function | I FunctionValueWithoutEnvironment |
| Plan | V4 direct call checks on captures, destination free even before consumption | plan / plan | P DirectCallNeedsEnvironment, WriteOfFull |
| Type | VT2 existing node with arity zero gives descriptor | type / type_descriptor | I OpenType |
| Instantiate | VT3 existing node, exactly its arity in borrowed descriptors, produces descriptor. No frame bound on the list, see Findings | instantiate / instantiate | I TypeArity |
| Select | VS interface exists, argument count agrees, descriptors including receiver, member present throughout or valid choice, yields object or descriptor respectively. No frame bound on the list, see Findings | select / select | S MissingMember, UnknownChoice |
| Sealed | V4 object to I32 | sealed / sealed_of | I ClassMismatch |
| Jump | V3 target exists | label / run next block | T UnknownBlock |
| Branch | V3 both targets, V4 integer selector | branch / branch | T ClassMismatch |
| Switch | V3 every target including default, V4 integer selector | switch / switch | T UnknownBlock |
| Call | V3 resume, V4 direct target without environment and exact arguments, indirect reference disjoint from consumed arguments | call or call_value / call or call_value | T Arity, ConsumedTwice |
| TailCall | same callee checks, forwards result summary without resume | tail_call or tail_call_value / tail_call or tail_call_value | T DirectCallNeedsEnvironment |
| TestWorld | V3 resume, V4 constructor takes none, members borrow receiver and labelled references, object result. No frame bound on the list, see Findings | world / world_member | W Arity, ClassMismatch |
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

## Findings

* **Open, missing rule: 24 Instantiate, 30 Select, 46 TestWorld, and the
  slice rows of Intrinsic (34 list.slice, 36 str.slice, 37 bytes.slice).**
  V2 bounds the Host list but not these borrowed lists, which can repeat a
  slot. In each probe below `verify` returned Ok on a two-slot frame. The
  generator passes count 3 to nexus_instantiate, nexus_select, nexus_world
  or nexus_intrinsic. By inspection, Session::operands calls list with
  maximum 2, so the bridge answers a defect before reading the array. The
  stepper forwards the list without this check. This is an admission
  discrepancy, not evidence of an unchecked memory read. The probes ran the
  verifier only, not either executor. Owners should apply the Host frame
  bound, register FrameTooSmall and test three slots as the restored
  control. Reproduction from InstKind examples:
  1. Instantiate: change types[2].head to 2 (arity three), pass slot 0
     three times to the existing Instantiate.
  2. Select: give implementations[0].arguments three copies of TypeRef(0)
     and pass slot 0 three times as arguments in addition to the receiver.
  3. Host: set slots to two, clear block 0 instructions and replace its
     terminator with TestWorld Environment borrowing slot 0 three times,
     writing slot 1 and resuming at block 1. Return slot 1 there.
  4. Cell: set slots to two. Build an empty list in slot 0, read cell 0 of
     it into slot 1, drop slot 0, then apply list.slice to slot 1 three
     times, writing slot 0. A cell has no observed class, so V4 lets one
     slot stand for the list and both bounds.
* **Closed here.** RULES omitted Build/ClassMismatch (interface descriptor)
  and Host/FrameTooSmall. Both now have exact location witnesses in the
  exhaustive matrix. Host and world tests now mutate every registry row.
* **08, 36 and 63, source positions and residual patterns.** The checked
  MatchArm carries pattern and body only. A refusal of an arm uses the
  match origin, let uses the pattern site. No source-reachable residual
  was identified after packed patterns landed. Keep the defensive
  `other pattern` refusal for constructed IR (lower/lib.rs
  `atk_native_refused_before_lowering` constructs a Void literal pattern).
  It cannot justify promoting the inventory row. Refer retirement of the
  source gap to 36 and the inventory sweep, and arm origins to 08 if a
  source refusal returns. No new position is inferred from the body.
* **Open, 27 with 37: a constant Bytes construction.** The specification
  makes a construction of constants a constant expression
  ([02](../../../spec/02-type-system.md#constant-expressions-and-constant-patterns)),
  so this source is valid. Checked with `checked` of
  lower/tests/support/plans.rs it reports RuntimeInvalidCheckedProgram,
  "expected a value of Bytes, found a wrapper".

  ```vib
  fn pick labelled {xs: Bytes be Bytes([1u8])} returns r: U8 do return 1u8 endfn
  fn sample returns r: U8 visibility @public do return pick() endfn
  ```

  `fold` in types/check/callables.rs builds Value::Wrapper for every wrapper
  construction, while the value of the library type is Value::Bytes.
  Changing `fold` alone is not enough: `expand_level` in
  types/check/expr/patterns.rs reads the wrapper shape to expand a constant
  pattern and does not take Value::Bytes apart. The same folded value also
  reaches `consequence` in types/check/expr/guards.rs. `Str` is also a
  wrapper in source. Neither of those two was probed. The owner should
  repair the default and hold a constant pattern of a Bytes module value.
* **Open, 45 with 26: an assertion as a function value.**
  [04 assertions](../../../spec/04-programs-and-packages.md#assertions)
  allows the use in tests and gives a failure the span of the call. Four
  temporary workspaceTest cases bound an assertion to a local and called
  it. The interpreter reports the span of that call in each failure.
  * `assert.true` on false: the stepper and native both report a span in
    `@std.assert`, the declaration.
  * `assert.equal` on unequal records, at a closed type and at an open one:
    both executors end with the observation error "no call of
    `assert.equal` is at @std.assert". `compared` in
    conformance/src/test_root.rs finds the type by the origin of the call.
  * `assert.equal` on equal records at an open type passes on all three.

  The body Input::Registry in lower/emit.rs applies the row at the origin of
  the declaration. A direct call avoids this because the lowering applies
  the row at the call. At an open type that body also skips the packing of
  `open_equality`, so the type to render would still be missing once the
  origin is right. The owner should carry the origin of the call and the
  descriptor through the indirect path, and add these cases.
* **Already promoted.** Step 39 (9f50ba7f) moved
  V2-GRANT-test-directory-conflict and its -computed variant, step 48
  (a5a7efd4) moved V2-RUNTIME-invocation-gaps. Both stepper and Windows
  columns already read matched. Keep the M2 columns pending.

## Verification

Exit evidence on `m1/66-verifier-audit`, tested at f2d16f12e3b65c1ab085859da0aac504b6becdf7 over base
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
