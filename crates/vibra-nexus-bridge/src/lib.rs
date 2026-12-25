//! The bridge between generated machine code and Nexus: the C ABI, the
//! launcher, and the static archive. **One of the two crates of the workspace
//! that contain `unsafe`**, with `vibra-fs-scope`; `crates/vibra-conformance`'s
//! `architecture_boundary` tests enforce that, and that this crate's lint
//! tables are the workspace's with `unsafe_code` allowed and every `unsafe`
//! block required to carry a `// SAFETY:` comment.
//!
//! This is the contract the code generator is written against. It is
//! PROVISIONAL until the native-execution chapter of the runtime specification
//! is approved, and nothing here is advertised by any command.
//!
//! # How a program runs
//!
//! The archive contains `main`, the launcher's process entry. `main` hands the
//! address of the data symbol [`PROGRAM_SYMBOL`] (`vibra_program`), a
//! [`VibraProgram`], to the profile the archive was built with. It is an
//! address because the object may be of another version, whose descriptor has
//! another layout: admission reads the version through it, and reads the rest
//! as a `VibraProgram` only when the version is [`ABI_VERSION`].
//!
//! [`launch`] [`admit`]s the whole descriptor, and nothing of a refused one
//! runs. Its second half is the one launch of both profiles: it builds the driver of
//! the profile and calls [`vibra_host::launch::launch`], the launch sequence of
//! every executor, with the plan, the shape, and the ceiling the descriptor
//! carried: startup, the entry, and the release of every grant at each ending.
//! The process writes the diagnostic of the ending to standard error, one line
//! (`<code> <message>`, and `<sourceId>:<start>..<end>` when the location is
//! known), and ends with [`exit_status`] of it. The runtime writes nothing to
//! standard output, which belongs to the program.
//!
//! The `system` profile ([`launch_system`]) gives the driver of the system, an
//! unbounded quota, and the limit [`SYSTEM_MEMORY_LIMIT`].
//!
//! The entry runs under the dispatcher [`vibra_nexus::run`], the same one that
//! drives the reference stepper, which calls the step function of the function
//! on top of the context's frames:
//!
//! ```c
//! uint32_t step(NexusContext *ctx, uint32_t resume_block);
//! ```
//!
//! A step runs the function from block `resume_block` up to and including its
//! next checkpoint (call, tail call, host transfer, return, or the first read
//! of a module value), and returns a status: [`STATUS_CONTINUE`] `0` (the
//! context has a frame to continue), [`STATUS_DONE`] `1` (the entry returned),
//! [`STATUS_TRAP`] `2` (a trap is recorded), [`STATUS_EXHAUSTED`] `3` (the host
//! event), [`STATUS_FAILED`] `6` (an assertion did not hold and its failure is
//! recorded), [`STATUS_REDUCTIONS`] `7` (the test reached its work limit), and `4`, [`STATUS_WAIT`], reserved for v0.0.4 and never answered
//! today. An `await` is a call or a tail call whose callee is a plan, through
//! [`nexus_await`] or [`nexus_tail_await`]. A step keeps nothing outside the context. Quota is a runtime control
//! that generated code never sees.
//!
//! A step's body is a switch on `resume_block` over its blocks. Instructions
//! are routine calls; `Jump` is a jump; `Branch` and `Switch` call
//! [`nexus_branch`] and [`nexus_switch`] and jump to the block they answer; a
//! checkpoint calls the transfer routine and returns its status. A routine
//! that answers anything but [`STATUS_CONTINUE`] (and, for
//! [`nexus_global`], [`STATUS_PROCEED`]) ends the step with that status.
//! Slots are named by index; values never leave the context.
//!
//! # Layout of the descriptor
//!
//! Little-endian, 64-bit targets only (every field below is naturally
//! aligned; a pointer is 8 bytes). Strings are UTF-8, length-prefixed by their
//! table, never NUL-terminated. All reserved fields are zero; a nonzero one is
//! refused. `T[len @ ptr]` is a [`VibraTable`]: `ptr` (8 bytes) then `len`
//! (8 bytes, a count of elements); `ptr` may be null only when `len` is zero.
//!
//! `VibraProgram`, 256 bytes, alignment 8, found under the symbol
//! `vibra_program`:
//!
//! | Offset | Size | Field | Meaning |
//! | --- | --- | --- | --- |
//! | 0 | 4 | `abi` | must equal [`ABI_VERSION`]; checked before anything else is read |
//! | 4 | 4 | `registry_major` | the runtime's registry major |
//! | 8 | 4 | `registry_minor` | at most the runtime's registry minor |
//! | 12 | 4 | `entry` | function index of the entry; its operands are the rows of `params`, and it takes no environment |
//! | 16 | 8 | `function_count` | the length of `functions` |
//! | 24 | 8 | `block_count` | the sum of the `blocks` of every function |
//! | 32 | 16 | `functions` | `VibraFunction[len @ ptr]`, at least one, at most 2^24 |
//! | 48 | 16 | `globals` | `u32[len @ ptr]`: for module value *i*, the index of its initializer function (no operand, no environment) |
//! | 64 | 16 | `constants` | `VibraConstant[len @ ptr]` |
//! | 80 | 16 | `symbols` | `VibraTable<u8>[len @ ptr]`: host registry symbols, each a UTF-8 string, all rows of the runtime's registry: the operations of every host transfer and those startup performs, the only ones [`nexus_host`] performs |
//! | 96 | 16 | `triple` | `u8[len @ ptr]`, UTF-8: the target triple, [`ARCHIVE_TRIPLE`] |
//! | 112 | 16 | `baseline` | `u8[len @ ptr]`, UTF-8: the CPU baseline, [`ARCHIVE_BASELINE`] |
//! | 128 | 16 | `origins_digest` | `u8[len @ ptr]`, UTF-8: `sha256:` and the SHA-256 of the bytes of `origins` |
//! | 144 | 16 | `origins` | `u8[len @ ptr]`: the origin table, as [`launch_data::encode_origins`] writes it; ordinal *n* is row *n - 1*, ordinal 0 is no origin |
//! | 160 | 16 | `launch_record` | `u8[len @ ptr]`: the launch record, as [`launch_data::encode`] writes it |
//! | 176 | 16 | `params` | `VibraParam[len @ ptr]`: the entry's parameters, in order |
//! | 192 | 16 | `types` | `VibraType[len @ ptr]`: the nodes of the type table, in index order, at most 2^24 |
//! | 208 | 16 | `type_components` | `u32[len @ ptr]`: the component lists of all nodes, end to end, at most 2^24 |
//! | 224 | 16 | `implementations` | `VibraImplementation[len @ ptr]`: the rows of the implementation table, in order, at most 2^24 |
//! | 240 | 16 | `implementation_words` | `u32[len @ ptr]`: the words of all rows, end to end, at most 2^24 |
//!
//! `VibraFunction`, 24 bytes, alignment 8: offset 0, 8 bytes, `step` (a
//! non-null [`VibraStep`]); 8, 4, `slots` (at most [`MAX_FRAME_SLOTS`], 65 536);
//! 12, 4, `params`; 16, 4, `env` (`0` or `1`; `1` means the function value is
//! passed in the slot after the parameters); 20, 4, `blocks` (the
//! number of resume blocks, at least 1). Required: `params + env <= slots`.
//!
//! `VibraConstant`, 24 bytes, alignment 8: offset 0, 4, `kind`
//! ([`CONSTANT_STR`] 0, [`CONSTANT_BYTES`] 1, [`CONSTANT_ATOM`] 2); 4, 4,
//! `reserved`; 8, 16, `data` (`u8[len @ ptr]`, UTF-8 for `str` and atom).
//!
//! `VibraParam`, 32 bytes, alignment 8: offset 0, 16, `leaf` (`u8[len @ ptr]`,
//! UTF-8, the grant leaf with its `@`); 16, 4, `optional` (`0` or `1`); 20, 4,
//! `some` and 24, 4, `none` (the two variant indices of an optional leaf's
//! `Option`, `0` and `1` in either order; zero for a required leaf); 28, 4,
//! `reserved`.
//!
//! `VibraType`, 16 bytes, alignment 4: offset 0, 4, `form` (a code of
//! [`vibra_nexus::types::form`], `0` to `24`); 4, 4, `head` (a head row for
//! the forms `15` and `18` to `23`, the component count of a tuple, the
//! position of a parameter, zero for every other form); 8, 4, `first` (the
//! position of the node's first component in `type_components`); 12, 4,
//! `count` (the number of components). A component is the index of an earlier
//! node. A program without a type has two empty tables. The object holds no
//! head row and no name of a type.
//!
//! `VibraImplementation`, 32 bytes, alignment 4: offset 0, 4, `interface`
//! (a number the rows of one interface share); 4, 4, `binders` (the number of
//! binders its keys are open in, at most [`MAX_FRAME_SLOTS`]); 8, 4,
//! `receiver` (the node of the receiver key); 12, 4, `first` (the position of
//! the row's first word in `implementation_words`); 16, 4, `arguments`, 20, 4,
//! `choices` and 24, 4, `members` (the counts of its positional argument keys,
//! its choices and its members); 28, 4, `reserved`. Its words are its
//! argument keys, its choices, then for each member, by ascending number, the
//! number and the index of its entry function, which takes an environment.
//! Keys and choices are nodes of the type table, open in at most the row's
//! binders, and every binder is a parameter a key reaches. A program without
//! an implementation has two empty tables.
//!
//! A frame is `[parameters][environment][everything else]`; slot indices are
//! within `slots`. Operand lists cross as a pointer to `u32` slot indices and a
//! count that may not exceed the running function's `slots`. The targets of a
//! switch cross as a pointer to `u32` blocks and a count of at most
//! [`MAX_SWITCH_TARGETS`], which no frame bounds. The reply shape of
//! a host transfer crosses as a pointer to `u32` words, the first the count of
//! its cases, which must be the operation's before another word is read.
//!
//! # Admission
//!
//! [`admit`] checks the facts of [`ADMISSION_FACTS`] in their order and stops
//! at the first that does not hold. A [`Refusal`] is the diagnostic
//! `@tool.incompatibleArtifact`: it names the fact, the value found, and the
//! value wanted, and it is made before any driver is built and before any code
//! runs. Nothing is read through an address of the descriptor before the
//! length beside it is checked.
//!
//! | Fact | Holds when |
//! | --- | --- |
//! | [`Fact::Abi`] | `abi` is [`ABI_VERSION`] |
//! | [`Fact::Registry`] | `registry_major` is the runtime's, `registry_minor` is not above it, and every symbol is a registry row |
//! | [`Fact::Counts`] | the two counts are those of the tables, and the function, module value, and constant tables are well formed: a step and at least one block for each function, an `env` of `0` or `1`, a frame that holds the operands and at most [`MAX_FRAME_SLOTS`] slots, an entry and initializers that are functions, initializers that take no operand, and constants of a defined kind |
//! | [`Fact::Types`] | `types` and `type_components` have at most 2^24 elements each, checked before either address is read; every `form` is a code of the table of forms; the component lists tile `type_components` (the first node starts at 0, each starts where the one before it ends, the last ends at the table's length); and the canonical rules hold: every component is below its node, a form without components has none, a list and an intent have one, a tuple's head is its count, a scalar form and a list have head 0, a parameter's position is below [`MAX_FRAME_SLOTS`], two nodes with one head row have one form and one count, no node nests more than 64 levels, and no two nodes are equal |
//! | [`Fact::Implementations`] | `implementations` and `implementation_words` have at most 2^24 elements each, checked before either address is read; each row's `reserved` is 0 and its words tile `implementation_words` (the first row starts at 0, each starts where the one before it ends, the last ends at the table's length); each member names a function that takes an environment; every key and choice is a node of the type table open in at most the row's binders, at most [`MAX_FRAME_SLOTS`]; every binder is a parameter a key reaches; and each row's members ascend |
//! | [`Fact::Target`] | `triple` and `baseline` are those the archive was built for |
//! | [`Fact::Origins`] | `origins_digest` is the digest of `origins`, which decodes |
//! | [`Fact::LaunchRecord`] | `launch_record` decodes, and each recipe identity is that of its recipe |
//! | [`Fact::Policy`] | each recipe decodes, with the policy it holds; `symbols` has every operation the bindings make startup perform, and no operation of an interface outside the ceiling of the launch record |
//! | [`Fact::EntryShape`] | the entry function takes one operand for each row of `params` and no environment, and the rows are the leaves of the launch record, in order, by name and by optionality |
//!
//! Whether a driver exists for what the launch record asks is none of these
//! facts: the launch sequence asks the driver.
//!
//! A block named to a routine (`resume`, a branch or switch target) must be
//! below the `blocks` of the running function, and the dispatcher checks the
//! `resume` it reads from the context the same way; otherwise the toolchain
//! defect is recorded.
//!
//! # The harness profile
//!
//! With the cargo feature `harness` the crate has `harness::launch_harness`,
//! which launches an admitted program as [`launch`] does, on a deterministic
//! world read from standard input after admission, and under a quota. Its
//! standard output is
//! one `@targetRun.v2` document, and the counters of the context, the units it
//! charged and the calls of each routine among them, go to standard error: see
//! the documentation of the `harness` module. The shipped `system` launcher does
//! not contain any of it, and its archive counts neither.
//!
//! ## The root record and the frame
//!
//! The harness also runs the object of a *harness root*: an object whose
//! `launch_record` field holds a root record where a binary's holds its launch
//! record. Both layouts are private to the toolchain's own tests. They are
//! written here once, and [`vibra_host::root_data`] is their one codec. Each is
//! one VIBON record in its canonical spelling, and a reader refuses any other
//! spelling, any other version, and any field it does not know.
//!
//! The root record, at most as long as a launch record:
//!
//! ```text
//! {format: @rootRecord.v1 root: @expression}
//! {format: @rootRecord.v1 root: @test tests: [3u32 0u32 7u32]}
//! ```
//!
//! `root` is the kind of the root. An `@expression` root runs the entry. A
//! `@test` root is a table of tests: `tests`, present exactly for it, lists the
//! function of each test in discovery order, at least one, at most 65536, and
//! none twice. Each root takes no operand and no environment. Only tests can
//! require ordinary host symbols. The harness-only `nexus_world` routine binds
//! the root at row zero and runs the six registry members at rows one to six.
//! The parameter table is empty and other fields of the descriptor are as for a
//! binary. No argument and no input selects a root or a test. To [`admit`], and
//! so to the `system` profile, the record is no launch record: the object is
//! refused at [`Fact::LaunchRecord`], before any step.
//!
//! The frame, one line of standard output ended by one line feed:
//!
//! | Field | Value |
//! | --- | --- |
//! | `format` | `@rootFrame.v4` |
//! | `root` | the `root` of the record |
//! | `ending` | `@returned`, status 0; `@trap` and `@memoryExhausted`, the status of that ending on the platform |
//! | `diagnostics` | a list of `{code level origin}`: the code and its level, and the origin `{sourceId start end}` when the ending has one. Empty for `@returned`; the one of the trap for `@trap`; the one of the host event, without origin, for `@memoryExhausted` |
//! | `counters` | `{yields peakFrames tailTransfers peakLive live retained}`, each a `u64`: of the context when the run ended and its result was released; `retained` is what the module values keep and the bytes of the type nodes the context interned, which it never frees |
//! | `dispatches` | a list of `{op invocation room}`: the host operations the run submitted. A root has no host, so the list is empty |
//! | `payload` | present exactly for `@returned` of an expression root: the structural tree of the result, a list of nodes whose first is the result |
//! | `types` | present exactly when the payload reaches a type node the context interned at run time: a list of `{index form head components}`, those nodes in index order, each after its components. `form` and `head` are as in the type table of the descriptor, and `components` are indices of that table or of earlier rows |
//! | `table` | present exactly for a test table: its `tests`, as the record lists them |
//! | `reports` | present exactly for a test table: one report for each test of `table`, in its order |
//!
//! The frame of a test table ends `@returned`, status 0, whatever its tests
//! did, with no diagnostic, zero counters and no dispatch: each test runs in a
//! context of its own, and what it did is in its report, `{ending diagnostics
//! counters dispatches trace failure}`. A nonempty audit trace is carried as
//! canonical text alongside the independently counted submissions. A fixture
//! conflict ends `@invalid` at the await. Other endings are `@passed`, `@failed` (an
//! assertion did not hold), `@trap`, `@reductions` (one originless
//! `@tool.limitExceeded`) or `@memoryExhausted`; `diagnostics`,
//! `counters` and `dispatches` are those of the test, as for an expression
//! root. `failure` is present exactly for `@failed`: `{row origin expected
//! actual types}`, the assertion row's symbol, the origin of its call when it
//! has one, and for `assert.equal` alone the trees of both operands, expected
//! first, and `types`, present exactly when they reach a type node the context
//! interned at run time, as for a payload.
//!
//! A node is `{node: @scalar class bits}`, `{node: @object kind variant first
//! count}` (its cells are the `count` nodes from `first`), `{node: @text kind
//! text}`, `{node: @bytes kind bytes}` (lowercase hexadecimal), `{node:
//! @opaque kind}` or `{node: @type index}`, the leaf of a type descriptor:
//! the index of a node of the program's type table, which the reader holds to
//! the table of the program it built, or of a row of `types`. Every node but
//! the first is a cell of
//! exactly one object, and a value that several cells hold is written once
//! for each.
//!
//! # Safety argument
//!
//! `unsafe` is used for five things only, each a single operation with a
//! `// SAFETY:` comment: (a) turning the handle generated code passes back
//! into the session, (b) reading the descriptor (its version first, through its
//! address), its tables, a list of indices, and a reply shape with explicit
//! lengths, (c) calling a step function through its pointer, (d) declaring
//! `#[unsafe(no_mangle)] extern "C"` items and the one extern static, and (e)
//! ignoring `SIGPIPE` on Linux and macOS, in `main`. The audit of every site is
//! `docs/roadmap/v0.0.3/m1/bridge-audit.md`. No pointer into the value store or
//! the cell stack crosses the
//! boundary, and no routine panics: a routine that is misused records the
//! toolchain-defect trap and answers a status. The archive is built with the
//! workspace profile, in which a panic would unwind; Cargo cannot set
//! `panic = "abort"` for one package, but a panic in an `extern "C"` function
//! aborts the process rather than unwinding into generated code, and the
//! workspace lints deny the constructs that panic.

mod abi;
mod admission;
// The crate's own unit-test harness would define a second `main` beside the
// launcher's, so the entry point is not part of a `cfg(test)` build. The
// tests are integration tests, which link the library.
#[cfg(not(test))]
pub mod entry;
mod generated;
mod launcher;
// For readers of emitted objects, which are crates that link the bridge as a
// library; the runtime archive holds none of it.
#[cfg(feature = "library")]
mod owned;
mod routines;

#[cfg(feature = "harness")]
pub mod harness;

// The public items of each module are the crate's, whole: an item a module
// gains is exported by that module's line.
pub use abi::*;
pub use admission::*;
pub use generated::*;
pub use launcher::*;
#[cfg(feature = "library")]
pub use owned::*;
pub use routines::*;
/// The formats of the launch record and of the origin table, whose bytes the
/// descriptor carries.
pub use vibra_host::launch_data;
pub use vibra_nexus::MAX_FRAME_SLOTS;
