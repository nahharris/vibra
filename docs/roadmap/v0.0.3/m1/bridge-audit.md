# Bridge audit

Scope is the [bridge source](../../../../crates/vibra-nexus-bridge/src)
at ABI 28, in the library, `system` and `harness` configurations, on the three
targets: `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu` and
`aarch64-apple-darwin`. The integration tests are separate crates. Each source file numbers its unsafe keywords
from one in reading order, including declarations, function types and
export attributes. lib.rs has none outside comments. The hygiene test
`every_bridge_unsafe_site_has_an_audit_row` compares the ordered list with
the rows below, including the Windows-only development runtime and its
[entry shim](../../../../crates/vibra-nexus-bridge/worker_main.rs). It uses the existing line-comment convention and counts
whole words even in literals or block comments. Review changes within a
site manually, including replacements that preserve a file's count.

[Native execution](../../../spec/06-runtime.md#native-execution) requires
verified IR before emission. The verifier establishes indices, classes,
arity, ownership, block and resume ranges. It cannot establish the
provenance of a foreign address. The additional obligations follow. The rows
hold on every target. What differs between targets is in
[Conventions and architectures](#conventions-and-architectures), and what
the runtime trusts of the host is in the
[assumptions of M2](../m2/driver-audit.md#assumptions).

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
  The C entry point is the outer abort boundary. In the harness profile the
  launch runs on the thread that `on_stack` in
  [harness.rs](../../../../crates/vibra-nexus-bridge/src/harness.rs) starts
  when the arguments carry the `stack` control, and otherwise on the main
  thread. The thread is scoped, so `main` waits for it and reads the status
  after its join. The raw address of the descriptor is computed on the thread
  that uses it, and no borrow crosses.
- **E** — R for process life. One linked object supplies the static and
  one non-library archive defines main. In the Windows development
  worker only, the entry object defines main and the pinned DLL supplies
  the launcher and bridge routines in the same fresh process. No reference to a current layout
  is needed to take the raw address. No unwind through the CRT. On POSIX the
  start code of Rust's standard library does not run, because the archive
  defines the C `main`: see [The start on POSIX](#the-start-on-posix).
- **C** — [services.rs](../../../../crates/vibra-codegen/src/services.rs)
  imports the bridge signatures. One archive owns the reserved names,
  with world confined to harness. Symbol addresses remain fixed for the
  image lifetime. Exporting creates no borrow. The C ABI forbids unwinding
  across calls. A Rust panic escaping the body aborts.
- **S** — C plus one live stack Session per step. Image borrows the context
  exclusively, passes its opaque handle and suspends access until return.
  Generated code passes it back synchronously on the same thread, never
  retains or dereferences it. That thread is whichever one runs the launch:
  the Session is made, used and dropped there and is never shared, so no
  routine needs an atomic operation or a fence, on x86-64 or on arm64. Each routine reborrows exclusively for its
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
except X, O, Z and G. M drives every routine of `ROUTINES`, and counts that it
did, with live handles and malformed scalar arguments. It passes only null,
unaligned or whole lists, never a list shorter than its count: no test can
show a count that overstates its allocation, because the bridge cannot see it.
N checks early refusal, without dereferencing an invalid address. U checks
names independently of exercising the body.

- A — atk_native_admission_table
- F — the_dispatcher_calls_no_step_at_a_block_its_function_lacks and the_bridge_drives_the_demo
- G — a_stack_control_gives_the_launch_its_own_thread, and
  [non_tail_recursion_a_hundred_thousand_deep_completes_natively](../../../../crates/vibra-build/tests/it/depth.rs)
  with a launch on a 256 KiB thread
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
| `entry.rs#6` | main, through on_stack → launch_harness | linked prefix and verified steps | E, R for the thread | X, G |
| `entry.rs#7` | direct PE shim to development launcher export | Windows x64 C signature in pinned DLL only | E | X |
| `entry.rs#8` | development launcher contract | one call with a generated descriptor and matching live functions | D, E | X |
| `entry.rs#9` | development launcher to launch_system | full admission in a fresh child, never calls the harness | E | X |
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
| `routines.rs#55` | Select → nexus_select export | unique ROUTINES symbol and C signature | C | U, M, N |
| `routines.rs#56` | Select → nexus_select body | receiver, member or choice, W and destination | W | M, N |
| `routines.rs#57` | Sealed → nexus_sealed export | unique ROUTINES symbol and C signature | C | U, M, N |
| `routines.rs#58` | Sealed → nexus_sealed body | interface slot and destination | S | M, N |
| `routines.rs#59` | TestWorld → nexus_world export | unique ROUTINES symbol and C signature | C | U, M, N |
| `routines.rs#60` | TestWorld → nexus_world body | harness row, W arity, destination and resume | W | M, N |
| `routines.rs#61` | Reduce → nexus_reduce export | unique ROUTINES symbol and C signature | C | U, M, N |
| `routines.rs#62` | Reduce → nexus_reduce body | live running frame and reduction counter | S | M, N |
| `worker_main.rs#1` | development entry imports | generated descriptor and pinned runtime import library, address only | D, E | X |
| `worker_main.rs#2` | direct PE entry to main export | private executable only, Windows x64 system signature, no arguments | E | X |
| `worker_main.rs#3` | main to vibra_dev_launch | matching pinned DLL beside the image, process lifetime | D, E | X |

## What each routine checks

A routine receives numbers and addresses from generated code. A number it
checks makes the row sound whatever the program is. An address it cannot check
rests on the emitter. A refused argument is the defect trap, never a panic.

| Routines | Checked by the bridge | Left to the emitter |
| --- | --- | --- |
| every routine | the handle is not null (`routine`) | the handle is the one the step was given |
| `nexus_call`, `nexus_tail_call`, `nexus_plan` | the function index, that it has no environment, and the arity (`direct`); the operands (`operands`); for `nexus_call` the block after it (`block`) | the extent of the list |
| `nexus_call_value`, `nexus_tail_call_value` | the origin (`origin`), the operands, the callable, and for the first the block | the extent of the list |
| `nexus_await`, `nexus_tail_await` | the origin, the plan slot, and for the first the block | nothing |
| `nexus_host` | the operands, that the number is a row of `HOST_OPERATIONS` and one the program lists, the shape (`shape`), the empty destination, the block | the extents of the list and of the shape |
| `nexus_world` | the row, its count, the operands, the empty destination, the block; in the `system` archive it answers the defect alone | the extent of the list |
| `nexus_intrinsic` | the row, the operands, the empty destination, the origin | the extent of the list |
| `nexus_build`, `nexus_function`, `nexus_instantiate`, `nexus_select` | the kind, function, template or part, and the operands | the extent of the list |
| `nexus_switch` | the count against `MAX_SWITCH_TARGETS`, null, alignment, the chosen block | the extent of the list |
| `nexus_global`, `nexus_trap`, `nexus_scalar`, `nexus_op` | the global, its initializer and the block; the trap and the origin; the class; the operator | nothing |
| `nexus_ret`, `nexus_constant`, `nexus_copy`, `nexus_move`, `nexus_drop`, `nexus_cell`, `nexus_variant`, `nexus_type`, `nexus_sealed`, `nexus_branch`, `nexus_reduce` | every slot, index and block, in the runtime's `Context` | nothing |

`list` refuses a null and an unaligned address and a count over its limit before
it makes a slice. `Image::step` in
[generated.rs](../../../../crates/vibra-nexus-bridge/src/generated.rs) checks the
function index and the block before each call of a step, and takes a status it
does not know for the defect trap.

The tests of [misuse.rs](../../../../crates/vibra-nexus-bridge/tests/it/misuse.rs)
hold these checks: M and N for all routines, and for the lists
`a_misused_host_transfer_is_a_defect_that_reaches_no_driver`,
`the_targets_of_a_switch_have_a_bound_of_their_own`,
`a_misused_row_is_a_defect_that_leaves_the_store_unchanged` and
`a_misused_plan_is_a_defect_that_leaves_the_store_unchanged`; for the blocks
`a_block_past_the_running_functions_blocks_is_a_toolchain_defect`.

## Conventions and architectures

The generated code and the archive agree on a C signature for each routine, for
the step functions, and for `main`. What could differ:

| Subject | Windows x64 | Linux x86-64 | macOS arm64 | Held by |
| --- | --- | --- | --- | --- |
| Integer arguments in registers | 4, the rest on the stack above 32 bytes of shadow space | 6 | 8 | `the_routines_have_no_parameter_on_which_the_conventions_differ`: at most eight parameters, each 32 or 64 bits wide, no aggregate and no float |
| A narrow integer | the upper bits are undefined | the caller extends to 32 bits by custom | the caller must extend to 32 bits | the same test: no parameter is narrower than 32 bits |
| Arguments on the stack | 8 bytes each | 8 bytes each | their natural size, packed | none is passed on the stack on arm64, since eight registers hold every signature |
| Variadic call | none | none in generated code | the variable arguments go on the stack | generated code makes none. The bridge calls `libc::signal`, which is not variadic. Those of the filesystem adapter are in [its audit](../m2/filesystem-audit.md) |
| Reserved register | none | none | `x18` | the register allocator of Cranelift never allocates it; no test of this repository looks |
| Memory ordering | strong | strong | weak | the runtime shares nothing between threads while a program runs. The one second thread is that of the `stack` control: its start and its join order all accesses. No test could fail for a missing fence, because there is no shared datum to miss one |
| Alignment | unaligned loads work | the same | the same for plain loads, not for atomic ones | the bridge reads through Rust references, so an unaligned address is undefined on all three and is refused first (`list`, `read`): L, M and `the_sections_of_each_object_are_known_and_none_holds_unwind_data` for what the emitter aligns |
| Page size | 4 KiB | 4 KiB | 16 KiB | the bridge maps no memory. The standard library rounds a stack size up to a page when the system refuses it. The one size the tests use, 256 KiB, is a multiple of both, so the rounding is not tested |
| Guard page and probes | generated code has no stack probe | the same | the same | `the_native_frame_of_a_step_is_smaller_than_a_guard_page` in [clif.rs](../../../../crates/vibra-codegen/tests/it/clif.rs): at most 256 bytes for every program of the suite. The largest are 96, 32 and 16 bytes |
| Return address | plain | plain | not signed: the target is `arm64`, not `arm64e` | `the_header_names_the_platform_and_no_version` reads the subtype |

The names without a file are in
[the tests of the generator](../../../../crates/vibra-codegen/tests/it). They
read objects of all three targets on every host. The tests of the key run in the
jobs of Windows, Linux and macOS, except Z, which has one half for each POSIX
target.

**Unwinding.** No object of the three holds unwind data, so nothing may unwind
through a step. A panic in a routine reaches the end of an `extern "C"` function,
where Rust aborts, before any generated frame. A panic between the dispatcher and
`main` crosses Rust frames alone, and `main` aborts it. From the harness thread
the join carries it to `on_stack`, which raises it again on the main thread, and
`main` aborts it there. No test makes a routine panic: none is known to. M and N
show that malformed arguments do not.

## The start on POSIX

The archive defines `main`, so the C runtime enters it and `lang_start` of the
Rust standard library never runs. What that leaves out, and what stands for it:

| Left out | Consequence | State |
| --- | --- | --- |
| `SIGPIPE` set to ignored | a write to a closed pipe would end the process | `ignore_broken_pipes` does it, before any thread exists: Z |
| standard streams that are closed are opened on `/dev/null` | the first file opened would take the number of a stream | the leaf of a closed stream is refused, and the adapter moves its descriptors above the three: `an_open_never_takes_the_number_of_a_closed_stream`, `a_stream_the_process_lacks_is_refused_after_a_directory_is_held`. The random source is an [open assumption](../m2/driver-audit.md#the-random-source) |
| the handler that reports a stack overflow of the main thread | an overflow is a plain fault of the system, with no line on standard error | trusted: the machine state of a program is on the heap (`non_tail_recursion_a_hundred_thousand_deep_completes_natively`), so its depth does not reach the native stack |
| the arguments of the process | `std::env::args_os` reads them from the loader on both systems | `smoke_linux_arguments`, `smoke_macos_arguments` |

On Windows the same start code is absent. The rows for the overflow handler and
the arguments hold there too: the arguments come from the system's own command
line (`smoke_windows_arguments`).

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
- M2 step 18 found that M left out four exports, `nexus_select`,
  `nexus_sealed`, `nexus_world` and `nexus_reduce`: only N reached them, and N
  stops at the null handle, so no test drove their bodies with malformed
  arguments. M now drives all thirty and fails when it misses one. The four
  behaved as their rows said.
- M2 step 18 found the frame of a step without a stated bound, although no
  target has stack probes. It is small, and the test named above now holds it.
- Open, by construction: a list whose count overstates its allocation, and a
  handle that is not null and not the dispatcher's, are not detected. The
  emitter is trusted for both, and O with
  `the_descriptor_bytes_decode_to_the_program` reads what it emits.
