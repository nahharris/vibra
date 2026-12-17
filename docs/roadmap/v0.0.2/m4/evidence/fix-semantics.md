# M4 gate 2: the fixes of the semantics review

Step [29](../steps/29-fix-semantics.md). The findings and their rulings are
in the [review](review-semantics.md). Two parts fixed them, each in its own
branch, and the integrator merged the two. The branches are squashed into
one commit of the standing branch.

| Part | Model | Findings |
| --- | --- | --- |
| R, the runtime side | Opus 5.5 | P-01 to P-07, Q-02, N-01 to N-04 |
| L, the lowering and build side | Astra 6.3 | Q-01, Q-03 to Q-06, and task 3 |
| L, finished by the integrator | Opus 5.5 | Q-07 to Q-10 |

Part L's builder was stopped by a usage limit before its report. The
integrator read its diff whole and, for each of its findings, undid the fix
on the merged tree and saw the named tests fail.

## Part L

| Finding | Tests | With the fix undone | What changed |
| --- | --- | --- | --- |
| Q-01 | `vibra-lower` `lib.rs`: `packed_constructors_are_refused_before_emission`, `packed_patterns_and_dict_are_refused_but_package_wrappers_lower` | the first fails | the preflight refuses the constructors of the library roles `Str` and `Bytes` as the forms `STR_CONSTRUCTOR` and `BYTES_CONSTRUCTOR`; nothing is allocated. A pattern over either and a `Dict` were refused before, and a package's own wrapper of a list still lowers |
| Q-03 | `vibra-ir` `effects.rs`: `recursive_constant_types_follow_representations_but_skip_callable_signatures`; `vibra-lower` `host.rs`: `constants_cannot_smuggle_a_model_through_a_wrapper` | both fail | the check of a constant is the walk that decides `Encodable`, which follows each declared type once. The signature of a callable holds no value, so it is not followed for a constant |
| task 3 | `vibra-lower` `lib.rs`: `model_dispatch_depends_on_reachable_widening`; `host.rs`: `a_call_a_model_could_receive_is_refused`; `vibra-conformance` `lowered_host.rs`: `an_unused_model_leaves_grant_dispatch_static` | without the rule the first fails; with every call bound to the grant the first two fail | below |
| Q-05 | `vibra-build` `refusal.rs`: `unavailable_points_to_the_literal_or_call_in_the_source`, `a_refused_form_is_unavailable_and_emits_nothing` | both fail | `LowerError::Refused` carries the origin of the refused node, or of the first call that reaches a registry body, and the diagnostic its source and span |
| Q-06 | `refusal.rs`: `file_failure_creating_the_work_directory`, `file_failure_removing_the_previous_executable` | both fail | a file failure names the target, the triple, and the toolchain, through the function the coded failures use. Windows only: elsewhere both print `NOT RUN` |
| Q-04 | `vibra-build` `pipeline.rs`: `a_list_of_the_ceilings_symbols_fails_the_build`, `the_descriptors_list_adds_what_startup_performs` | both fail | the tests hand each false list to `build_object` itself, through a slot that exists in test builds only |
| Q-07 | none: the claim is narrowed | | the row of step 27 claims the status, the order, and an unchanged directory, and names the bridge's test that counts driver calls |
| Q-08 | `architecture_boundary.rs`: `a_test_edge_is_no_production_edge`, `a_test_edge_that_becomes_a_production_edge_is_seen` | with the bridge made a production dependency of `vibra-build`, the first fails | every edge that only the tests of a native crate have is listed, and held to `dev-dependencies` |
| Q-09 | `vibra-build` `object.rs`: `the_leaves_have_the_entrys_order_and_the_plan_that_of_startup` | no defect to undo: the comment was wrong, the code right | the comment, and both orders pinned |
| Q-10 | none: a recipe | | step 26 builds both archives |

**Task 3.** The flow facts of a body keep every target they had, and record
beside them which targets are unconditional, which wait for a widening, and
to which interfaces the body widens. `CheckedProgram::for_entry` solves one
work list: a waiting target is released when a reached body widens to its
interface, in whichever order the call and the widening are met. The set of
bodies and the set of widened interfaces only grow and are finite, so it
ends, at the least fixed point. `CheckedProgram::reachable` and
`CheckedProgram::static_contract_target` answer from that one solution, so
the lowering and the build identity cannot disagree. An interface value does
not widen again, so a widening to another interface releases nothing.

## Part R
Test files are under `crates/<package>/tests/it/`. "Before" is the decisive line on the unfixed code.

| Finding | Tests | Before | What changed | Commit |
| --- | --- | --- | --- | --- |
| P-01 | `vibra-exec` `classes.rs`: `a_parameter_keeps_its_class_at_a_join`, `every_parameter_that_reaches_a_join_is_held_to_its_use`, `a_parameter_that_joins_in_a_loop_is_held_to_its_use`, `an_answered_parameter_has_the_class_of_its_argument`, `a_tail_call_answers_what_its_callee_returns`, `a_plan_keeps_the_class_of_its_answer_on_its_way_to_the_await`, `a_chain_of_plans_that_answer_plans_reaches_a_fixed_point`, `a_function_that_answers_its_parameter_serves_every_class` | left `Ok(())`, right `ClassMismatch { slot: Slot(0), expected: IntScalar, found: Ref }` (join); the same at `Slot(2)` for call, await and tail call | The verifier follows a parameter's class through joins, loops, calls, awaits and tail calls, to a least fixed point | `9af54a24` |
| N-03 | `classes.rs`: `a_plan_has_no_parts_to_read` | left `Ok(())`, right `ClassMismatch { slot: Slot(1), expected: Object, found: Ref }` | `Cell` and `Variant` require an object that is not a plan | `9af54a24` |
| P-04 | `classes.rs`: `an_option_of_the_entry_has_the_two_indices_of_an_option`; bridge `admission.rs`: `a_parameter_row_is_required_or_optional_and_nothing_else` (three new rows) | verifier: left `Ok(())`, right `InvalidOptionIndices { param: 0, some: 5, none: 5 }`; admission: left "the optional leaf `@dir`", right "optional 1, some 2, none 0, reserved 0" | Only `(0, 1)` and `(1, 0)` are accepted, in both places | `9af54a24`, `a52d02a3` |
| Q-02 | `vibra-codegen` `admitted.rs`: `a_list_that_lacks_an_operation_of_a_body_is_refused`; bridge `launch.rs`: `an_operation_the_list_lacks_is_a_defect_that_reaches_no_driver`; bridge `misuse.rs`: `an_unlisted_operation_is_a_defect_that_reaches_no_driver` | generator: left `None`, right `Some(UnlistedOperation("env.readArgs"))`; `nexus_host`: left status 5, right 1001 | New `EmitError::UnlistedOperation`; `nexus_host` refuses an operation the descriptor does not list, before any driver call | `a52d02a3` |
| P-02 | bridge `launch.rs`: `a_list_that_lacks_the_startup_operation_is_refused`; bridge `admission.rs`: three new `Policy` rows in the admission table | left `Launched(Entered(Returned(5)))`, right `Refused(Policy(... "a list without env.readArgs" ...))` | Admission requires each startup operation to be listed, and each listed operation's interface to be in the ceiling | `a52d02a3` |
| P-03 | bridge `boundary.rs` (new file): `a_number_of_the_boundary_belongs_to_its_version` | No defect to fix. With trap numbers, constant kinds or statuses swapped, this was the only test that failed (101 passed, 1 failed) | Test only: a literal table of every number of the boundary, tied to `ABI_VERSION` | `82e2719d` |
| N-01 | `vibra-host` `launch_data.rs`: `missing_or_cyclic_dependencies_reach_startup_admission_with_every_leaf`; bridge `launch.rs`: `a_plan_with_no_startup_order_is_refused_by_startup_admission` | `called Result::unwrap() on an Err value: Field("after")` | The decoder keeps every leaf and startup admission decides. The build side (`from_inputs`) still refuses | `a241a133` |
| N-04 | `vibra-host` `launch_data.rs`: `a_reserved_word_names_no_leaf` | `@if`: left `Ok(true)`, right `Err(Leaf(LeafName("@if"), "name"))` | A reserved word is refused at every part of a leaf's name | `a241a133` |
| P-05 | bridge `demo.rs`: `an_initializer_has_the_frame_its_function_declares`; bridge `misuse.rs`: `the_dispatcher_calls_no_step_at_a_block_its_function_lacks` | No defect to fix. One slot more in `nexus_global` gave a different peak and failed the test (and two others); with the `resume` check removed: "block 2 left: (Completed, Some(2))" | Tests only | `82e2719d` |
| P-06 | bridge `misuse.rs`: `the_targets_of_a_switch_have_a_bound_of_their_own` | The code was right and the words wrong. With the bound the old words claimed: "3 targets", left `Trapped(InvalidCheckedProgram)`, right `Completed` | The three contract texts name `MAX_SWITCH_TARGETS` | `eae548cf` |
| P-07 | bridge `admission.rs`: `a_descriptor_of_the_old_layout_is_refused_by_its_version`, now on an object of exactly 96 bytes passed by address; `hygiene.rs`: `atk_native_bridge_no_ambient`, `atk_native_profile_separate` | Did not compile: `error[E0308]: expected &VibraProgram, found *const VibraProgram`. No run-time failure exists to show, since forming the reference is not itself a read | `admit`, `launch` and both profiles take `*const VibraProgram`. The version is read through the pointer, and a reference is formed only when it matches; a compile-time assertion keeps `Fact::Abi` first | `eae548cf` |
| N-02 | None: words only, by the ruling | Not applicable | `context.rs`, `entry.rs` of `vibra-nexus` and row I13 say that a run starts at 1 and cannot reach the end. No trap added | `c21f8afa` |

### Which fact owns each new check

- **Startup operations and the ceiling: `Fact::Policy`.** Q8 orders the facts by what each check needs. The plan and the ceiling can both be compared only once every recipe is decoded, and this is the first such fact. Chapter 06, "Registry versioning", makes startup's operations part of the required symbols. `Fact::Registry` still compares symbols with the registry alone.
- **`Option` indices: `Fact::EntryShape`**, which already read the parameter rows.
- **Leaf names and the leaves' order: `Fact::LaunchRecord`** refuses a reserved word. A missing or cyclic `after` is no longer its concern: startup admission decides it.
- **An operation of a body: the generator**, which alone has the bodies. `nexus_host` is the last defence.

### Existing test expectations that changed

Each follows a ruling; none was loosened.

- `vibra-exec` `inst_kinds.rs` and `intrinsic.rs` expect `ExpectedClass::Object` for cell and variant reads (N-03).
- `vibra-nexus-eval` `grants.rs` and bridge `stepper.rs` no longer use the index pair `(2, 7)`, and `vibra-codegen` `clif.rs` uses `(0, 1)` in place of `(5, 9)` (P-04).
- `missing_or_cyclic_dependencies_cannot_drop_leaves_from_the_plan` expected `Field("after")`. Its replacement, named under N-01, still requires every leaf (N-01).
- The test records of the bridge and of `vibra-codegen` now have a ceiling of every interface; it was empty, which the ceiling check refuses (P-02).
- The admission fuzz must now reach every fact, `Policy` included.
- `hygiene.rs` pins the new body of `main` and the new parameter of `launch_system` (P-07).

Commits are those of the part's branch.

### What the verifier does not see

It accepts a plan wherever it asks only for a reference: the grant or an
argument of a host call, an operand of an intrinsic, an indirect callee.
The class of an answer is followed through one level of plan. The class of
a cell read from an object, of the answer of a function value, and of a
deeper answer is not followed. The runtime checks a value where it needs a
reference, an object, or a plan; a branch, a switch, and a scalar operation
read the bits of their cell, so there the class rests on the lowering. The
module documentation of `verify.rs` says so.

## Tabled, with owners

| Part of a finding | Owner |
| --- | --- |
| Q-01, the conversions that pack `Bytes` and `Str` | step 33: rows of the gap inventory |
| Q-06, a diagnostic code for a file of the build | Hannah |
| P-05, the value of `SYSTEM_MEMORY_LIMIT` | step 33: a note of the inventory's header |

N-01 is tested in process, through the launcher of both profiles, and not on
a linked executable: the build refuses to write such a record.
