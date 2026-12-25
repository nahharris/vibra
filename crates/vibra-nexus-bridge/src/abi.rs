//! The data layout of a native program: [`VibraProgram`] and the types it
//! points to, and the status and code constants of the routines.
//!
//! Everything here is `#[repr(C)]`, fixed-width, and free of Rust-only types,
//! so a code generator can emit a descriptor as a data section. The crate
//! documentation gives the layout field by field; the size and offset
//! assertions below and the layout test keep that table honest.

use std::fmt;

use vibra_ir::Trap;
use vibra_ir::external::IntegerType;
use vibra_nexus::{IntOp, ScalarOp};

/// The version of the boundary between generated code and the runtime. It is
/// the one [`vibra_nexus::admit`] checks.
pub const ABI_VERSION: u32 = vibra_nexus::ABI_VERSION;

/// The symbol the launcher looks for: the one data symbol a program defines.
pub const PROGRAM_SYMBOL: &str = "vibra_program";

/// Status of a step function and of a routine: the step reached a checkpoint
/// and the context has a frame to continue. For a routine that is not a
/// checkpoint it means "done, carry on".
pub const STATUS_CONTINUE: u32 = 0;
/// Status: the entry returned and its result is in the context.
pub const STATUS_DONE: u32 = 1;
/// Status: a trap was recorded in the context.
pub const STATUS_TRAP: u32 = 2;
/// Status: the memory limit was reached, the host event.
pub const STATUS_EXHAUSTED: u32 = 3;
/// Status reserved for `Wait` (decision N23, v0.0.4). Nothing returns it
/// today, and the dispatcher treats it as a defect of the program.
pub const STATUS_WAIT: u32 = 4;
/// Status of [`crate::nexus_global`] only: the module value was already
/// initialized and is now in `dst`. No frame was pushed, so the step carries
/// on at its `resume` block instead of returning.
pub const STATUS_PROCEED: u32 = 5;
/// Status: an assertion did not hold and its failure is recorded in the
/// context. Only [`crate::nexus_intrinsic`] answers it, for an assertion row.
pub const STATUS_FAILED: u32 = 6;
/// The test item exhausted its reduction budget.
pub const STATUS_REDUCTIONS: u32 = 7;

/// `nexus_scalar` class: `char`, `void`, and integers up to 32 bits.
pub const CLASS_I32: u32 = 0;
/// `nexus_scalar` class: the 64-bit integers.
pub const CLASS_I64: u32 = 1;
/// `nexus_scalar` class: `f32` as its bits.
pub const CLASS_F32: u32 = 2;
/// `nexus_scalar` class: `f64` as its bits.
pub const CLASS_F64: u32 = 3;

/// `nexus_op`: wrapping 64-bit addition.
pub const OP_I64_ADD: u32 = 0;
/// `nexus_op`: wrapping 64-bit subtraction.
pub const OP_I64_SUB: u32 = 1;
/// `nexus_op`: 64-bit equality, an `I32` `0` or `1`.
pub const OP_I64_EQ: u32 = 2;
/// `nexus_op`: signed 64-bit less-than, an `I32` `0` or `1`.
pub const OP_I64_LT_S: u32 = 3;

/// `nexus_op`: the sum of two integers of one type, saturated at the bounds of
/// the type. This and the eight constants after it are the operations of the
/// unchecked integer family; the code of one operation at one integer type is
/// `OP_INT_* | ((INT_TYPE_* + 1) << OP_INT_TYPE_SHIFT)`, so the codes `0` to
/// `3` above keep their values and an integer operation never collides with
/// them. The operands are cells of the type's class: `I32` up to 32 bits (a
/// signed type sign-extended to 32 bits, an unsigned one zero-extended) and
/// `I64` at 64.
pub const OP_INT_ADD: u32 = 4;
/// `nexus_op` integer operation: the difference, saturated.
pub const OP_INT_SUB: u32 = 5;
/// `nexus_op` integer operation: the product, saturated.
pub const OP_INT_MUL: u32 = 6;
/// `nexus_op` integer operation: the quotient truncated toward zero, saturated.
/// A zero divisor is a defect of the program; the lowering branches around the
/// division.
pub const OP_INT_DIV: u32 = 7;
/// `nexus_op` integer operation: the remainder with the dividend's sign. A zero
/// divisor is a defect of the program.
pub const OP_INT_REM: u32 = 8;
/// `nexus_op` integer operation: `left * 2^amount`, saturated; the amount is a
/// `u32` cell.
pub const OP_INT_SHIFT_LEFT: u32 = 9;
/// `nexus_op` integer operation: `floor(left / 2^amount)`; the amount is a
/// `u32` cell.
pub const OP_INT_SHIFT_RIGHT: u32 = 10;
/// `nexus_op` integer operation: equality, an `I32` `0` or `1`.
pub const OP_INT_EQUAL: u32 = 11;
/// `nexus_op` integer operation: less-than in the order of the type, an `I32`
/// `0` or `1`.
pub const OP_INT_LESS: u32 = 12;
/// Where the integer type sits in the code of an integer operation.
pub const OP_INT_TYPE_SHIFT: u32 = 8;
/// Integer type `i8` of an integer operation's code.
pub const INT_TYPE_I8: u32 = 0;
/// Integer type `i16` of an integer operation's code.
pub const INT_TYPE_I16: u32 = 1;
/// Integer type `i32` of an integer operation's code.
pub const INT_TYPE_I32: u32 = 2;
/// Integer type `i64` of an integer operation's code.
pub const INT_TYPE_I64: u32 = 3;
/// Integer type `u8` of an integer operation's code.
pub const INT_TYPE_U8: u32 = 4;
/// Integer type `u16` of an integer operation's code.
pub const INT_TYPE_U16: u32 = 5;
/// Integer type `u32` of an integer operation's code.
pub const INT_TYPE_U32: u32 = 6;
/// Integer type `u64` of an integer operation's code.
pub const INT_TYPE_U64: u32 = 7;

/// The code of integer operation `operation` (`OP_INT_*`) at integer type
/// `integer` (`INT_TYPE_*`).
#[must_use]
pub const fn int_op_code(operation: u32, integer: u32) -> u32 {
    operation | (integer.wrapping_add(1) << OP_INT_TYPE_SHIFT)
}

/// The `nexus_op` code of `op`: the one mapping from the runtime's operation to
/// the wire, with no wildcard, so a new `ScalarOp` does not compile until it has
/// a code. [`decode_scalar_op`] is its inverse, and a test holds the two to
/// every operation and to every code.
#[must_use]
pub const fn encode_scalar_op(op: ScalarOp) -> u32 {
    match op {
        ScalarOp::I64Add => OP_I64_ADD,
        ScalarOp::I64Sub => OP_I64_SUB,
        ScalarOp::I64Eq => OP_I64_EQ,
        ScalarOp::I64LtS => OP_I64_LT_S,
        ScalarOp::Int(operation, integer) => int_op_code(
            match operation {
                IntOp::Add => OP_INT_ADD,
                IntOp::Sub => OP_INT_SUB,
                IntOp::Mul => OP_INT_MUL,
                IntOp::Div => OP_INT_DIV,
                IntOp::Rem => OP_INT_REM,
                IntOp::ShiftLeft => OP_INT_SHIFT_LEFT,
                IntOp::ShiftRight => OP_INT_SHIFT_RIGHT,
                IntOp::Equal => OP_INT_EQUAL,
                IntOp::Less => OP_INT_LESS,
            },
            match integer {
                IntegerType::I8 => INT_TYPE_I8,
                IntegerType::I16 => INT_TYPE_I16,
                IntegerType::I32 => INT_TYPE_I32,
                IntegerType::I64 => INT_TYPE_I64,
                IntegerType::U8 => INT_TYPE_U8,
                IntegerType::U16 => INT_TYPE_U16,
                IntegerType::U32 => INT_TYPE_U32,
                IntegerType::U64 => INT_TYPE_U64,
            },
        ),
    }
}

/// The operation a `nexus_op` code names, or `None` for a code no operation has.
#[must_use]
pub fn decode_scalar_op(code: u32) -> Option<ScalarOp> {
    match code {
        OP_I64_ADD => return Some(ScalarOp::I64Add),
        OP_I64_SUB => return Some(ScalarOp::I64Sub),
        OP_I64_EQ => return Some(ScalarOp::I64Eq),
        OP_I64_LT_S => return Some(ScalarOp::I64LtS),
        _ => {}
    }
    let operation = match code & ((1 << OP_INT_TYPE_SHIFT) - 1) {
        OP_INT_ADD => IntOp::Add,
        OP_INT_SUB => IntOp::Sub,
        OP_INT_MUL => IntOp::Mul,
        OP_INT_DIV => IntOp::Div,
        OP_INT_REM => IntOp::Rem,
        OP_INT_SHIFT_LEFT => IntOp::ShiftLeft,
        OP_INT_SHIFT_RIGHT => IntOp::ShiftRight,
        OP_INT_EQUAL => IntOp::Equal,
        OP_INT_LESS => IntOp::Less,
        _ => return None,
    };
    let integer = match (code >> OP_INT_TYPE_SHIFT).checked_sub(1)? {
        INT_TYPE_I8 => IntegerType::I8,
        INT_TYPE_I16 => IntegerType::I16,
        INT_TYPE_I32 => IntegerType::I32,
        INT_TYPE_I64 => IntegerType::I64,
        INT_TYPE_U8 => IntegerType::U8,
        INT_TYPE_U16 => IntegerType::U16,
        INT_TYPE_U32 => IntegerType::U32,
        INT_TYPE_U64 => IntegerType::U64,
        _ => return None,
    };
    Some(ScalarOp::Int(operation, integer))
}

/// `nexus_build` kind: tuple.
pub const KIND_TUPLE: u32 = 0;
/// `nexus_build` kind: list.
pub const KIND_LIST: u32 = 1;
/// `nexus_build` kind: record.
pub const KIND_RECORD: u32 = 2;
/// `nexus_build` kind: variant (no cell for a `void` payload).
pub const KIND_VARIANT: u32 = 3;
/// `nexus_build` kind: wrapper.
pub const KIND_WRAPPER: u32 = 4;
/// `nexus_build` kind: interface value (the held value, then the descriptor
/// of its type).
pub const KIND_INTERFACE: u32 = 5;

/// `nexus_select` part: the entry of a member, as a function value.
pub const SELECT_MEMBER: u32 = 0;
/// `nexus_select` part: a choice, as a descriptor.
pub const SELECT_CHOICE: u32 = 1;

/// `nexus_trap` number: the trap of a program the toolchain should have
/// refused.
pub const TRAP_INVALID_CHECKED_PROGRAM: u32 = 1;
/// `nexus_trap` number: the trap of a host value the broker cannot accept.
pub const TRAP_INVALID_HOST_VALUE: u32 = 2;

/// The `nexus_trap` number of `trap`: the one place a trap is given a number,
/// with no wildcard, so a new trap does not compile until it has one. The
/// generator passes this number and [`trap_of_number`] reads it back.
#[must_use]
pub const fn trap_number(trap: Trap) -> u32 {
    match trap {
        Trap::InvalidCheckedProgram => TRAP_INVALID_CHECKED_PROGRAM,
        Trap::InvalidHostValue => TRAP_INVALID_HOST_VALUE,
    }
}

/// The trap a `nexus_trap` number names, or `None` for a number no trap has.
#[must_use]
pub const fn trap_of_number(number: u32) -> Option<Trap> {
    match number {
        TRAP_INVALID_CHECKED_PROGRAM => Some(Trap::InvalidCheckedProgram),
        TRAP_INVALID_HOST_VALUE => Some(Trap::InvalidHostValue),
        _ => None,
    }
}

/// Constant kind in [`VibraConstant`]: a `str`, UTF-8.
pub const CONSTANT_STR: u32 = 0;
/// Constant kind in [`VibraConstant`]: a `bytes`.
pub const CONSTANT_BYTES: u32 = 1;
/// Constant kind in [`VibraConstant`]: an atom without its `@`, UTF-8.
pub const CONSTANT_ATOM: u32 = 2;

/// The opaque handle a step function receives and passes back to every
/// routine. It is the address of a runtime structure that lives for one step;
/// generated code must not read it, keep it past the step, or pass it to
/// another thread.
#[repr(C)]
#[derive(Debug)]
pub struct NexusContext {
    _private: [u8; 0],
}

/// A generated step function: runs the top frame from block `resume` up to and
/// including its next checkpoint, and answers a `STATUS_*` code.
pub type VibraStep = unsafe extern "C" fn(*mut NexusContext, u32) -> u32;

/// A pointer and an element count. A table of `len` elements of `T` starting
/// at `ptr`; `ptr` may be null only when `len` is zero. 16 bytes, 8-aligned.
#[repr(C)]
pub struct VibraTable<T> {
    /// The address of the first element.
    pub ptr: *const T,
    /// The number of elements, not bytes.
    pub len: u64,
}

impl<T> VibraTable<T> {
    /// The empty table.
    pub const EMPTY: Self = Self {
        ptr: std::ptr::null(),
        len: 0,
    };

    /// A table over `items`. The table does not keep `items` alive.
    #[must_use]
    pub const fn new(items: &[T]) -> Self {
        Self {
            ptr: items.as_ptr(),
            len: items.len() as u64,
        }
    }
}

impl<T> Clone for VibraTable<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for VibraTable<T> {}

impl<T> fmt::Debug for VibraTable<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VibraTable")
            .field("ptr", &self.ptr)
            .field("len", &self.len)
            .finish()
    }
}

/// A function of the program. 24 bytes, 8-aligned.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VibraFunction {
    /// The step function, never null.
    pub step: Option<VibraStep>,
    /// The slots of the function's frame: at most `MAX_FRAME_SLOTS`.
    pub slots: u32,
    /// The number of parameters.
    pub params: u32,
    /// `1` when the function takes an environment (the function value itself,
    /// in the slot after the parameters), `0` when not. Nothing else.
    pub env: u32,
    /// The number of resume blocks of the function, at least `1`. A resume
    /// or branch target is below it.
    pub blocks: u32,
}

/// A constant of the program. 24 bytes, 8-aligned.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VibraConstant {
    /// `CONSTANT_STR`, `CONSTANT_BYTES`, or `CONSTANT_ATOM`.
    pub kind: u32,
    /// Zero.
    pub reserved: u32,
    /// The bytes. Valid UTF-8 for a `str` and an atom.
    pub data: VibraTable<u8>,
}

/// One parameter of the entry. 32 bytes, 8-aligned.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VibraParam {
    /// The grant leaf the parameter is bound to, `@` included, UTF-8.
    pub leaf: VibraTable<u8>,
    /// `1` for an optional leaf, whose parameter is an `Option`, and `0` for
    /// a required one.
    pub optional: u32,
    /// The variant index of `some` in the `Option` of an optional leaf. Zero
    /// for a required one.
    pub some: u32,
    /// The variant index of `none` in the `Option` of an optional leaf. Zero
    /// for a required one.
    pub none: u32,
    /// Zero.
    pub reserved: u32,
}

/// A node of the program's type table. 16 bytes, 4-aligned. The object holds
/// no head row and no name of a type: `head` is a number two nodes share or
/// do not.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VibraType {
    /// The form: a code of [`vibra_nexus::types::form`].
    pub form: u32,
    /// The head: a head row, the component count of a tuple, the position of
    /// a parameter, or zero.
    pub head: u32,
    /// The position of the node's first component in
    /// [`VibraProgram::type_components`].
    pub first: u32,
    /// The number of components.
    pub count: u32,
}

/// One implementation of the program's implementation table. 32 bytes,
/// 4-aligned. Its keys and its choices are nodes of the type table open in
/// its binders. Its words are, from `first` in
/// [`VibraProgram::implementation_words`], the `arguments` keys of the
/// positional arguments, the `choices` choices, and for each of the `members`
/// members its number and its entry function.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VibraImplementation {
    /// The interface: a number the rows of one interface share.
    pub interface: u32,
    /// The number of binders the keys are open in.
    pub binders: u32,
    /// The receiver key.
    pub receiver: u32,
    /// The position of the row's first word.
    pub first: u32,
    /// The number of positional argument keys.
    pub arguments: u32,
    /// The number of choices.
    pub choices: u32,
    /// The number of members.
    pub members: u32,
    /// Zero.
    pub reserved: u32,
}

/// The name of the CPU baseline of every x86-64 target: the instructions the
/// architecture guarantees, and no feature a machine has beside them.
pub const X86_64_BASELINE: &str = "x86-64";

/// The name of the CPU baseline of every arm64 target, in the same sense.
pub const AARCH64_BASELINE: &str = "aarch64";

/// The triple this archive was built for.
pub const ARCHIVE_TRIPLE: &str = if cfg!(all(
    target_arch = "x86_64",
    target_os = "windows",
    target_env = "msvc"
)) {
    "x86_64-pc-windows-msvc"
} else if cfg!(all(
    target_arch = "x86_64",
    target_os = "linux",
    target_env = "gnu"
)) {
    "x86_64-unknown-linux-gnu"
} else if cfg!(all(target_arch = "x86_64", target_os = "macos")) {
    "x86_64-apple-darwin"
} else if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
    "aarch64-apple-darwin"
} else {
    "a triple the runtime has no name for"
};

/// The CPU baseline this archive was built for.
pub const ARCHIVE_BASELINE: &str = if cfg!(target_arch = "x86_64") {
    X86_64_BASELINE
} else if cfg!(target_arch = "aarch64") {
    AARCH64_BASELINE
} else {
    "a baseline the runtime has no name for"
};

/// The descriptor of a native program: the one thing the launcher reads, found
/// under the symbol [`PROGRAM_SYMBOL`]. 256 bytes, 8-aligned, on a 64-bit
/// target.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VibraProgram {
    /// The [`ABI_VERSION`] the program was generated for. Checked first: a
    /// program of another version is refused before any other field is read.
    pub abi: u32,
    /// The major of the host registry the program was generated for.
    pub registry_major: u32,
    /// The derived registry minor the program needs.
    pub registry_minor: u32,
    /// The index of the entry function.
    pub entry: u32,
    /// The number of functions, which is the length of `functions`.
    pub function_count: u64,
    /// The number of resume blocks of all the functions together.
    pub block_count: u64,
    /// The functions, at least one.
    pub functions: VibraTable<VibraFunction>,
    /// For each module value, the index of its initializer function.
    pub globals: VibraTable<u32>,
    /// The constants.
    pub constants: VibraTable<VibraConstant>,
    /// The host registry symbols the program names, each a UTF-8 string.
    pub symbols: VibraTable<VibraTable<u8>>,
    /// The triple the program was generated for, UTF-8.
    pub triple: VibraTable<u8>,
    /// The CPU baseline the program was generated for, UTF-8.
    pub baseline: VibraTable<u8>,
    /// The identity of the source-origin mapping, UTF-8: `sha256:` and the
    /// SHA-256 of the bytes of `origins`.
    pub origins_digest: VibraTable<u8>,
    /// The origin table, as `vibra_host::launch_data::encode_origins` writes
    /// it: ordinal `n` is row `n - 1`.
    pub origins: VibraTable<u8>,
    /// The launch record, as `vibra_host::launch_data::encode` writes it.
    pub launch_record: VibraTable<u8>,
    /// The entry's parameters, in order.
    pub params: VibraTable<VibraParam>,
    /// The type table: the nodes, in index order.
    pub types: VibraTable<VibraType>,
    /// The component lists of all nodes of `types`, end to end.
    pub type_components: VibraTable<u32>,
    /// The implementation table: the rows, in order.
    pub implementations: VibraTable<VibraImplementation>,
    /// The words of all rows of `implementations`, end to end.
    pub implementation_words: VibraTable<u32>,
}

// The descriptor is laid out for 64-bit targets: pointers are 8 bytes.
const _: () = assert!(size_of::<usize>() == 8);
const _: () = assert!(size_of::<VibraTable<u8>>() == 16);
const _: () = assert!(size_of::<VibraFunction>() == 24);
const _: () = assert!(size_of::<VibraConstant>() == 24);
const _: () = assert!(size_of::<VibraParam>() == 32);
const _: () = assert!(size_of::<VibraType>() == 16);
const _: () = assert!(align_of::<VibraType>() == 4);
const _: () = assert!(size_of::<VibraImplementation>() == 32);
const _: () = assert!(align_of::<VibraImplementation>() == 4);
const _: () = assert!(size_of::<VibraProgram>() == 256);
const _: () = assert!(align_of::<VibraProgram>() == 8);
