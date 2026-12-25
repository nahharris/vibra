# M1 step 67 · Bridge audit

Scope is the [bridge source](../../../../crates/vibra-nexus-bridge/src)
at ABI 27, including library and harness configurations. The integration
tests are separate crates. Each source file numbers its unsafe keywords
from one in reading order, including declarations, function types and
export attributes. lib.rs has none outside comments. The hygiene test
`every_bridge_unsafe_site_has_an_audit_row` compares the ordered list with
the 127 rows below. It uses the existing line-comment convention and counts
whole words even in literals or block comments. Review changes within a
site manually, including replacements that preserve a file's count.

[Native execution](../../../spec/06-runtime.md#native-execution) requires
verified IR before emission. The verifier establishes indices, classes,
arity, ownership, block and resume ranges. It cannot establish the
provenance of a foreign address. The additional obligations follow.

## Lifetime, aliasing and unwind key

- **D** — [descriptor.rs](../../../../crates/vibra-codegen/src/descriptor.rs)
  emits aligned, initialized, immutable blobs with relocations to the
  actual tables and code. The caller supplies one readable allocation per
  nonempty range, stable for admission. Before ABI agreement only the
  aligned version prefix is required. Matching ABI requires the whole
  valid Rust layout, including valid representations for optional steps.
  Shared slices stay local, copied values survive. T means MAX_TABLE_LEN
  (2^24 elements), B means MAX_DATA_LEN (2^30 bytes). Each read checks
  conversion and limit, returns an empty slice for zero, otherwise checks
  null and alignment. These limits times row sizes fit isize on the 64-bit
  targets. Neither alignment nor count proves allocation extent. Rust
  unwind drops partial owned data and ends borrows.
- **R** — D plus executable steps valid throughout execution. Launch
  borrows streams and the driver locally. Rust unwind ends those borrows.
  The C entry point is the outer abort boundary.
- **E** — R for process life. One linked object supplies the static and
  one non-library archive defines main. No reference to a current layout
  is needed to take the raw address. No unwind through the CRT.
- **C** — [services.rs](../../../../crates/vibra-codegen/src/services.rs)
  imports the bridge signatures. One archive owns the reserved names,
  with world confined to harness. Symbol addresses remain fixed for the
  image lifetime. Exporting creates no borrow. The C ABI forbids unwinding
  across calls. A Rust panic escaping the body aborts.
- **S** — C plus one live stack Session per step. Image borrows the context
  exclusively, passes its opaque handle and suspends access until return.
  Generated code passes it back synchronously on the same thread, never
  retains or dereferences it. Each routine reborrows exclusively for its
  call. Null traps before the cast. Scalar indices go to checked Rust APIs.
  Status returns convey failures, including packed selector results.
- **W** — S plus shared immutable u32 arrays disjoint from the session.
  [function.rs](../../../../crates/vibra-codegen/src/function.rs) emits
  pointer and count from the same list, null for empty. services.rs
  aligns data to four bytes. Session::list skips zero and checks bound,
  null, alignment and conversion before slicing. Operands fit the admitted
  frame, switch uses MAX_SWITCH_TARGETS. Host shape reads one word first,
  then only the registry case count plus SHAPE_HEADER after equality.
  shape_words supplies that extent. All sizes fit isize. Lists stay
  inside the call, even where a private helper's lifetime is unconstrained.

## Test key

Names are in [bridge integration tests](../../../../crates/vibra-nexus-bridge/tests/it)
except X and O. M exercises the routine surface with live handles and
malformed scalar arguments. N checks early refusal, without dereferencing
an invalid address. U checks names independently of exercising the body.

- A — atk_native_admission_table
- F — the_dispatcher_calls_no_step_at_a_block_its_function_lacks and the_bridge_drives_the_demo
- H — admission_matrix
- I — an_implementation_table_is_admitted_with_its_entries
- J — atk_native_admission_before_startup and atk_native_release_every_ending
- K — constants_symbols_and_origins_are_validated
- L — a_length_is_checked_before_its_address_is_read and an_admitted_program_owns_what_its_descriptor_carried
- M — random_misuse_never_panics_and_leaves_the_context_consistent
- N — newer_routines_reject_a_null_session_before_reading_operands
- O — [the_emitted_descriptor_is_admitted](../../../../crates/vibra-codegen/tests/it/admitted.rs)
- P — the_entry_has_the_leaves_of_its_launch_record
- U — the_routine_table_is_the_set_of_exported_symbols
- V — a_descriptor_of_the_old_layout_is_refused_by_its_version and the_first_mismatch_is_the_earlier_fact
- X — [the_first_executable_exits_with_the_programs_code](../../../../crates/vibra-build/tests/it/linked.rs) in both profiles
- Y — an_admitted_type_table_is_the_objects_node_for_node
- Z — [smoke_linux_closed_pipe and smoke_macos_closed_pipe](../../../../crates/vibra-build/tests/it/smoke.rs)

## Source inventory

| Site | Caller → operation | Required range or guarantee | Lifetime, aliasing, unwind | Test |
| --- | --- | --- | --- | --- |
| `abi.rs#1` | Image::step → VibraStep | Counts admits a present C step, resume below blocks | S | F |
| `admission.rs#1` | table readers → read | T, B or decoder limit per caller | D | L |
| `admission.rs#2` | read → from_raw_parts | checked nonempty aligned slice within limit | D | L |
| `admission.rs#3` | registry, origins, target, constant, parameter → read_text | B then UTF-8 | D | A |
| `admission.rs#4` | read_text → read | B bytes | D | A |
| `admission.rs#5` | admit, admit_root → check | ABI first in both fact lists | D | A |
| `admission.rs#6` | check → fact methods | prefix only for ABI, whole object thereafter | D | V |
| `admission.rs#7` | check → registry | current descriptor, registry versions | D | A |
| `admission.rs#8` | registry → read | T symbols | D | A |
| `admission.rs#9` | registry → read_text | one symbol from checked slice, B | D | A |
| `admission.rs#10` | check → counts | current descriptor, declared function count | D | A |
| `admission.rs#11` | counts → read | nonempty matching function count, T | D | A |
| `admission.rs#12` | counts → read | T global indices, checked against functions | D | A |
| `admission.rs#13` | counts → read | T constant rows | D | A |
| `admission.rs#14` | counts → constant | one row from constant slice | D | K |
| `admission.rs#15` | check → types | both lengths within T before either read | D | Y |
| `admission.rs#16` | types → read | T nodes copied for TypeTable::new | D | Y |
| `admission.rs#17` | types → read | T component indices copied for TypeTable::new | D | Y |
| `admission.rs#18` | check → implementations | both lengths within T after Types | D | I |
| `admission.rs#19` | implementations → read | T implementation rows | D | I |
| `admission.rs#20` | implementations → read | T words, checked row ends on copied data | D | I |
| `admission.rs#21` | check → origins | current descriptor, Target passed | D | K |
| `admission.rs#22` | origins → read_text | B digest bytes | D | K |
| `admission.rs#23` | origins → read | MAX_ORIGIN_BYTES, then digest and decode | D | K |
| `admission.rs#24` | check → launch_record | current descriptor through Origins | D | A |
| `admission.rs#25` | launch_record → read | MAX_RECORD_BYTES before decoding | D | A |
| `admission.rs#26` | check → entry_shape | admitted record and policy | D | P |
| `admission.rs#27` | entry_shape → read | MAX_LEAVES parameter rows | D | P |
| `admission.rs#28` | entry_shape → parameter | one row from parameter slice | D | P |
| `admission.rs#29` | check → abi | caller supplies 8-aligned prefix | D | V |
| `admission.rs#30` | abi → raw read | only first ABI field at offset zero | D | V |
| `admission.rs#31` | check → target | current descriptor after Implementations | D | A |
| `admission.rs#32` | target → read_text | B triple bytes | D | A |
| `admission.rs#33` | target → read_text | B baseline bytes | D | A |
| `admission.rs#34` | counts → constant | one checked constant row | D | K |
| `admission.rs#35` | constant → read_text or read | reserved zero, known tag, B payload | D | K |
| `admission.rs#36` | entry_shape → parameter | one checked parameter row | D | P |
| `admission.rs#37` | parameter → read_text | B leaf bytes | D | P |
| `admission.rs#38` | launch, run_harness, launch_harness, OwnedProgram, Rust callers → admit | prefix then current object, see finding | D | A |
| `admission.rs#39` | admit → check | ordered ADMISSION_FACTS, stop on failure | D | A |
| `admission.rs#40` | admit → entry | whole object, Counts checked function index | D | A |
| `admission.rs#41` | launch_harness → admit_root | same ABI prefix contract | D | H |
| `admission.rs#42` | admit_root → check | ordered SHARED_FACTS through Origins | D | H |
| `admission.rs#43` | admit_root → reference | whole object after shared checks | D | H |
| `admission.rs#44` | admit_root → read | MAX_RECORD_BYTES before root recognition | D | H |
| `entry.rs#1` | main → extern static | one linked descriptor, raw address only | E | X |
| `entry.rs#2` | build → system mark export | one archive, an immutable byte nothing reads | C | U |
| `entry.rs#3` | main → libc signal | SIGPIPE and SIG_IGN alone, no handler; Linux and macOS | first statement of main, before any thread; process-wide until exit | Z |
| `entry.rs#4` | CRT → main export | one archive, C signature, argv unopened | E | X |
| `entry.rs#5` | main → launch_system | linked prefix and verified steps | E | X |
| `entry.rs#6` | main → launch_harness | linked prefix and verified steps | E | X |
| `generated.rs#1` | dispatcher → Image::step → step | Counts, function lookup and resume below blocks, see finding | S | F |
| `harness.rs#1` | fixture → run_harness | launcher contract on entry descriptor | R | J |
| `harness.rs#2` | run_harness → admit | same prefix, then the current object | R | J |
| `harness.rs#3` | main or fixture → launch_harness | linked or fixture prefix and callable steps | R | H |
| `harness.rs#4` | launch_harness → admit_root | prefix then shared facts | R | H |
| `harness.rs#5` | launch_harness → admit | entry path once admit_root finds no root record; stdin read only after it | R | X |
| `harness.rs#6` | build → harness mark export | one archive, an immutable byte nothing reads | C | U |
| `launcher.rs#1` | run_system or fixture → launch | prefix and callable steps from profile | R | J |
| `launcher.rs#2` | launch → admit | descriptor contract through EntryShape | R | J |
| `launcher.rs#3` | launch_system or fixture → run_system | prefix and callable steps from system | R | J |
| `launcher.rs#4` | run_system → launch | entry subject to full admission | R | J |
| `launcher.rs#5` | main or fixture → launch_system | linked or fixture prefix and callable steps | R | X |
| `launcher.rs#6` | launch_system → run_system | same system descriptor | R | X |
| `owned.rs#1` | OwnedProgram::admit → admit | all tables rebuilt from live slices, present steps replaced by inert | D | O |
| `routines.rs#1` | operands, shape, nexus_switch → list | W, switch target bound or shape length | W | M |
| `routines.rs#2` | exports, selector → routine | non-null dispatcher handle to one Session | S | M |
| `routines.rs#3` | Call → nexus_call export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#4` | Call → nexus_call body | direct function, arity, W, destination and resume | W | M |
| `routines.rs#5` | Call → nexus_call_value export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#6` | Call → nexus_call_value body | callable slot, arity, W, destination and resume | W | M |
| `routines.rs#7` | TailCall → nexus_tail_call export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#8` | TailCall → nexus_tail_call body | direct function, arity and W | W | M |
| `routines.rs#9` | TailCall → nexus_tail_call_value export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#10` | TailCall → nexus_tail_call_value body | callable slot, arity and W | W | M |
| `routines.rs#11` | Await → nexus_await export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#12` | Await → nexus_await body | plan slot, origin, destination and resume | S | M |
| `routines.rs#13` | Await → nexus_tail_await export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#14` | Await → nexus_tail_await body | plan slot and origin | S | M |
| `routines.rs#15` | Host → nexus_host export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#16` | Host → nexus_host body | admitted symbol, grant, W, reply shape, destination and resume | W | M |
| `routines.rs#17` | Return → nexus_ret export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#18` | Return → nexus_ret body | live result slot | S | M |
| `routines.rs#19` | Global → nexus_global export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#20` | Global → nexus_global body | admitted initializer, destination and resume | S | M |
| `routines.rs#21` | Trap → nexus_trap export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#22` | Trap → nexus_trap body | known trap and bounded origin | S | M |
| `routines.rs#23` | Scalar → nexus_scalar export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#24` | Scalar → nexus_scalar body | empty destination, scalar class and bits | S | M |
| `routines.rs#25` | Constant → nexus_constant export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#26` | Constant → nexus_constant body | admitted pool index and destination | S | M |
| `routines.rs#27` | Copy → nexus_copy export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#28` | Copy → nexus_copy body | live source and empty destination | S | M |
| `routines.rs#29` | Move → nexus_move export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#30` | Move → nexus_move body | consumed source and empty destination | S | M |
| `routines.rs#31` | Drop → nexus_drop export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#32` | Drop → nexus_drop body | owned slot | S | M |
| `routines.rs#33` | Op → nexus_op export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#34` | Op → nexus_op body | scalar opcode, typed operands and destination | S | M |
| `routines.rs#35` | Intrinsic → nexus_intrinsic export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#36` | Intrinsic → nexus_intrinsic body | registry row, W, destination and origin | W | M |
| `routines.rs#37` | Build → nexus_build export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#38` | Build → nexus_build body | object kind, variant, W and destination | W | M |
| `routines.rs#39` | Cell → nexus_cell export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#40` | Cell → nexus_cell body | object slot, field index and destination | S | M |
| `routines.rs#41` | Variant → nexus_variant export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#42` | Variant → nexus_variant body | object slot and destination | S | M |
| `routines.rs#43` | Function → nexus_function export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#44` | Function → nexus_function body | environment function, W captures and destination | W | M |
| `routines.rs#45` | Plan → nexus_plan export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#46` | Plan → nexus_plan body | function, W captures and destination | W | M |
| `routines.rs#47` | Type → nexus_type export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#48` | Type → nexus_type body | admitted closed node and destination | S | M |
| `routines.rs#49` | Instantiate → nexus_instantiate export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#50` | Instantiate → nexus_instantiate body | admitted template, W arguments and destination | W | M |
| `routines.rs#51` | Branch → nexus_branch export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#52` | Branch → nexus_branch body | condition slot and two block indices | S | M |
| `routines.rs#53` | Switch → nexus_switch export | unique ROUTINES symbol and C signature | C | U, M |
| `routines.rs#54` | Switch → nexus_switch body | value, MAX_SWITCH_TARGETS words and default block | W | M |
| `routines.rs#55` | Select → nexus_select export | unique ROUTINES symbol and C signature | C | U, N |
| `routines.rs#56` | Select → nexus_select body | receiver, member or choice, W and destination | W | N |
| `routines.rs#57` | Sealed → nexus_sealed export | unique ROUTINES symbol and C signature | C | U, N |
| `routines.rs#58` | Sealed → nexus_sealed body | interface slot and destination | S | N |
| `routines.rs#59` | TestWorld → nexus_world export | unique ROUTINES symbol and C signature | C | U, N |
| `routines.rs#60` | TestWorld → nexus_world body | harness row, W arity, destination and resume | W | N |
| `routines.rs#61` | Reduce → nexus_reduce export | unique ROUTINES symbol and C signature | C | U, N |
| `routines.rs#62` | Reduce → nexus_reduce body | live running frame and reduction counter | S | N |

## Findings

- M4 step 18, descriptor admission, documentation clarified here. The old
  safety text required sound steps when called but did not spell out who
  carries that obligation after admission. Safe Generated::new retains
  them. The unsafe caller must cover later calls too. The linked path
  supplies process-lifetime code, and OwnedProgram installs inert code.
  M now drops the descriptor owner before dispatching static callbacks.
  No runtime change or unsound generated call was identified.
- Step 67 closed the direct refusal coverage gap for the four exports
  listed under N. Step 78 moved admission ahead of reading stdin
  ([admission.md](admission.md#admission-before-input)). It added no site
  and does not affect the lifetime of the descriptor.
- M2 step 05 added `entry.rs#3`. The archive defines the C `main`, so the
  start code of Rust's standard library does not run, and a write to a
  closed pipe ended the process by signal
  ([evidence](../m2/evidence/05-process-io.md#closed-pipe)).
