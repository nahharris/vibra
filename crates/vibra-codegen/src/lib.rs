//! The code generator: verified execution IR in, a native object file out,
//! with Cranelift (decisions N2, N11, N12).
//!
//! `emit(program, target, inputs)` writes one object. The program must have
//! passed [`vibra_exec::verify`]: the parameter is a
//! [`Verified`](vibra_exec::Verified), which only a successful verification
//! can build. The object follows the contract of `vibra-nexus-bridge`, the
//! only description of the boundary (decision N32):
//!
//! - one native function per execution-IR function, `vibra_fn_<n>`, local to
//!   the object, with the step signature `(ctx, resume) -> status`;
//! - a step is a switch on `resume` over the function's blocks. An instruction
//!   is one call of a `nexus_*` routine, the status is checked after every
//!   call, and a status other than `STATUS_CONTINUE` ends the step with it. A
//!   `Jump` is a jump; `Branch` and `Switch` call `nexus_branch` and
//!   `nexus_switch` and continue at the block they answer; `Call`,
//!   `TailCall`, `Return`, and `Trap` call their routine and return its
//!   status; `Global` carries on at its resume block when the routine answers
//!   `STATUS_PROCEED` and returns the status otherwise. A `Call` or `TailCall`
//!   whose callee is a plan is an `await`: `nexus_await`, which takes the
//!   resume block and saves it in the frame, or `nexus_tail_await`. A `Host`
//!   calls `nexus_host` and returns its status: it passes the position of its
//!   operation in the bridge's `HOST_OPERATIONS`, the address of its reply shape,
//!   and the resume block, which the routine saves. [`CALLS`] names the routines
//!   of each kind;
//! - no code for the parameters of the entry: they are rows of the descriptor
//!   and the first slots of the frame the entry's function declares, and
//!   `vibra_nexus::entry::Run`, which enters generated code as it enters the
//!   stepper, fills them before the first step;
//! - no generated function calls another one, and none touches memory through
//!   the context pointer: the only calls are to the routines. Operand lists are
//!   `u32` slot indices in read-only data, and so are the reply shapes, `u32`
//!   words that start with the count of their cases, each distinct one once;
//! - one exported data symbol, `vibra_program`, a `VibraProgram` with a
//!   relocation for every pointer, and the read-only data it points to: the
//!   tables of the program, the target's triple and the name of its CPU
//!   baseline, and the launch record, the origin table, and the digest of that
//!   table as the [`Inputs`] hold them. The generator computes no digest and
//!   decodes no record: it copies bytes.
//!
//! Emission is deterministic: the bytes depend on the program, the [`Target`],
//! and the [`Inputs`], and on nothing else. It is all or nothing: the
//! generator emits the kinds of [`GENERATED`], and a program that holds any
//! other kind is an [`EmitError`] that names the kind, with no part of the
//! program emitted. An intrinsic instruction reaches `nexus_intrinsic` with
//! the position of its row in the bridge's `INTRINSICS`, and a program that
//! holds a row outside that list is an [`EmitError`] that names the row.
//!
//! A trap reaches `nexus_trap` as the number the bridge's `trap_number` gives
//! it: the bridge defines the number of a trap, and this crate writes none.
//!
//! This crate links nothing and runs nothing.

mod cache;
mod descriptor;
mod emit;
mod error;
mod function;
mod services;
mod target;

pub use cache::with_function_cache;
pub use descriptor::Inputs;
pub use emit::{GENERATED, Listing, Object, emit, emit_with_listing};
pub use error::EmitError;
pub use function::{CALLS, op_code};
pub use target::{Architecture, HOST_TRIPLE, ObjectFormat, SUPPORTED_TRIPLES, Target};

/// Version of the generator that emitted the object.
pub const GENERATOR_VERSION: &str = cranelift_codegen::VERSION;
/// ABI written in every generated program descriptor.
pub const RUNTIME_ABI: u32 = vibra_nexus_bridge::ABI_VERSION;
