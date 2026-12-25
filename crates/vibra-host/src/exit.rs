//! The exit status of a built executable, for each platform
//! (`docs/spec/06-runtime.md`, "Entry outcome").
//!
//! An application code is the status, unchanged, on every platform. The
//! runtime's own endings have four fixed statuses, which
//! [`StatusTarget::status`] gives and nothing else states. On Linux and macOS
//! a status has eight bits, so those four are application codes too: a reader
//! tells the two apart by the ending the harness records, never by the status.
//!
//! Each table is a function of the target alone, so both are tested on every
//! host.

/// An ending of a built executable that is no returned application code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeEnding {
    /// A defect trap, of the program or of startup.
    DefectTrap,
    /// Memory exhaustion, of the program or of startup.
    MemoryExhausted,
    /// A leaf stopped startup.
    FailedStartup,
    /// A refused descriptor, or a refused binding plan.
    RefusedAdmission,
}

impl RuntimeEnding {
    /// Every ending, in the order of the specification's table.
    pub const ALL: [Self; 4] = [
        Self::DefectTrap,
        Self::MemoryExhausted,
        Self::FailedStartup,
        Self::RefusedAdmission,
    ];

    /// The status of this ending on the platform this crate is built for.
    #[must_use]
    pub const fn status(self) -> i32 {
        StatusTarget::HOST.status(self)
    }
}

/// The platforms that differ in the statuses of the runtime's endings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusTarget {
    /// Linux and macOS: a process has eight bits of exit status.
    Unix,
    /// Windows: a process has 32 bits of exit status.
    Windows,
}

impl StatusTarget {
    /// Every target.
    pub const ALL: [Self; 2] = [Self::Unix, Self::Windows];

    /// The platform this crate is built for.
    pub const HOST: Self = if cfg!(windows) {
        Self::Windows
    } else {
        Self::Unix
    };

    /// The status of a process that ended as `ending`.
    #[must_use]
    pub const fn status(self, ending: RuntimeEnding) -> i32 {
        match (self, ending) {
            (Self::Unix, RuntimeEnding::DefectTrap) => 101,
            (Self::Unix, RuntimeEnding::MemoryExhausted) => 102,
            (Self::Unix, RuntimeEnding::FailedStartup) => 103,
            (Self::Unix, RuntimeEnding::RefusedAdmission) => 104,
            (Self::Windows, RuntimeEnding::DefectTrap) => 1001,
            (Self::Windows, RuntimeEnding::MemoryExhausted) => 1002,
            (Self::Windows, RuntimeEnding::FailedStartup) => 1003,
            (Self::Windows, RuntimeEnding::RefusedAdmission) => 1004,
        }
    }

    /// The status of the parity harness for a failure of its own, which is no
    /// ending of a program: none of the four on either target. It is no part
    /// of the contract of an executable, and the harness then writes no
    /// document, which is what tells it from an application code.
    #[must_use]
    pub const fn harness_failure(self) -> i32 {
        match self {
            Self::Unix => 100,
            Self::Windows => 1000,
        }
    }
}
