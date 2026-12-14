//! Why [`crate::emit`] produces no object.

use std::fmt;

/// Why a program could not be turned into an object. Emission is all or
/// nothing: no variant leaves a partial object behind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitError {
    /// The target triple is not one this generator emits for.
    UnsupportedTarget(String),
    /// The program holds something the generator does not emit, named: for a
    /// kind outside `GENERATED`, by `vibra_exec::InstKind::name`.
    Unsupported(&'static str),
    /// The program holds an intrinsic instruction whose row is outside
    /// `vibra_nexus_bridge::INTRINSICS`, the rows `nexus_intrinsic` runs. The
    /// row is named by its wire symbol, such as `str.length`.
    UnsupportedIntrinsic(String),
    /// A function of the program asks for a host operation that
    /// `Inputs::symbols` lacks, named by its wire symbol, such as
    /// `fs.readText`. The caller's list is not that of the program: a defect of
    /// the toolchain.
    UnlistedOperation(&'static str),
    /// A count or a size of the program does not fit what the descriptor can
    /// state, named.
    TooLarge(&'static str),
    /// Cranelift, or the object writer, refused. The text is theirs.
    Backend(String),
    /// The generator and the bridge's contract disagree: a routine the
    /// generator needs is missing from, or differently shaped in,
    /// `vibra_nexus_bridge::ROUTINES`. A defect of the toolchain.
    Contract(String),
}

impl fmt::Display for EmitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedTarget(triple) => {
                write!(formatter, "cannot emit for the target `{triple}`")
            }
            Self::Unsupported(what) => {
                write!(formatter, "the code generator does not support {what}")
            }
            Self::UnsupportedIntrinsic(symbol) => {
                write!(
                    formatter,
                    "the code generator does not support the compiler row `{symbol}`"
                )
            }
            Self::UnlistedOperation(symbol) => {
                write!(
                    formatter,
                    "the required host symbols lack `{symbol}`, which the program asks for"
                )
            }
            Self::TooLarge(what) => {
                write!(formatter, "{what} is too large for the program descriptor")
            }
            Self::Backend(message) => {
                write!(formatter, "code generation failed: {message}")
            }
            Self::Contract(message) => {
                write!(formatter, "the bridge contract is not met: {message}")
            }
        }
    }
}

impl std::error::Error for EmitError {}
