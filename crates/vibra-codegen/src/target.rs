//! The targets the generator emits for, and the one place that fixes the
//! Cranelift settings. A [`Target`] is the half of a target profile that code
//! generation and admission read; `vibra-build` adds the half the link reads.

use cranelift_codegen::isa::{self, OwnedTargetIsa};
use cranelift_codegen::settings::{self, Configurable, Flags};

use vibra_nexus_bridge::{AARCH64_BASELINE, ARCHIVE_TRIPLE, X86_64_BASELINE};

use crate::error::EmitError;

/// The triples [`Target::new`] accepts.
pub const SUPPORTED_TRIPLES: &[&str] = &[
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "aarch64-apple-darwin",
];

/// The triple this code was built for, supported or not: the one the runtime
/// archive of the same build states at admission.
pub const HOST_TRIPLE: &str = ARCHIVE_TRIPLE;

/// The Cranelift settings of every target, stated once. Output depends on the
/// triple and on these values only: the ISA is found by name and no host CPU
/// is detected, so the architecture baseline is used and the object is the
/// same on every build machine.
///
/// - `opt_level = none`: nothing is optimized before parity with the stepper
///   is established (the plan forbids it).
/// - `is_pic = true`: the object links into a position-independent
///   executable on every target.
/// - `enable_verifier = true`: Cranelift checks every function it is given.
/// - `unwind_info = true`: Cranelift describes the frame of each function. The
///   object writer is not asked to write that down, so no object holds an unwind
///   section, and none is needed: no panic crosses a step function.
/// - Every other value restates the default of Cranelift 0.136.2, so a change
///   of Cranelift's defaults cannot change the object without a change here.
const FLAGS: &[(&str, &str)] = &[
    ("opt_level", "none"),
    ("is_pic", "true"),
    ("enable_verifier", "true"),
    ("unwind_info", "true"),
    ("regalloc_algorithm", "backtracking"),
    ("regalloc_checker", "false"),
    ("regalloc_verbose_logs", "false"),
    ("enable_alias_analysis", "true"),
    ("enable_nan_canonicalization", "false"),
    ("enable_pinned_reg", "false"),
    ("enable_llvm_abi_extensions", "false"),
    ("enable_multi_ret_implicit_sret", "false"),
    ("use_colocated_libcalls", "false"),
    ("libcall_call_conv", "isa_default"),
    ("tls_model", "none"),
    ("stack_switch_model", "none"),
    ("preserve_frame_pointers", "false"),
    ("machine_code_cfg_info", "false"),
    ("enable_probestack", "false"),
    ("probestack_strategy", "outline"),
    ("probestack_size_log2", "12"),
    ("enable_heap_access_spectre_mitigation", "true"),
    ("enable_table_access_spectre_mitigation", "true"),
    ("enable_incremental_compilation_cache_checks", "false"),
    ("enable_compact_unwind_abi", "false"),
    ("bb_padding_log2_minus_one", "0"),
    ("log2_min_function_alignment", "0"),
];

/// The container format of an object file and of the members of an archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectFormat {
    /// PE/COFF, of Windows.
    Coff,
    /// ELF, of Linux.
    Elf,
    /// Mach-O, of macOS.
    MachO,
}

/// The architecture of an object file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    /// x86-64.
    X86_64,
    /// arm64.
    Aarch64,
}

impl Architecture {
    /// The CPU baseline of every target of this architecture: the
    /// architecture's own, since no feature beyond it is enabled.
    #[must_use]
    pub const fn baseline(self) -> &'static str {
        match self {
            Self::X86_64 => X86_64_BASELINE,
            Self::Aarch64 => AARCH64_BASELINE,
        }
    }
}

/// A target the generator emits for, with the fixed flag set: its triple, and
/// the facts of the code that follow from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    triple: &'static str,
    format: ObjectFormat,
    architecture: Architecture,
    abi: &'static str,
}

impl Target {
    /// `x86_64-pc-windows-msvc`: a PE/COFF object.
    pub const WINDOWS_X64: Self = Self {
        triple: "x86_64-pc-windows-msvc",
        format: ObjectFormat::Coff,
        architecture: Architecture::X86_64,
        abi: "windows_fastcall",
    };
    /// `x86_64-unknown-linux-gnu`: an ELF object.
    pub const LINUX_X64: Self = Self {
        triple: "x86_64-unknown-linux-gnu",
        format: ObjectFormat::Elf,
        architecture: Architecture::X86_64,
        abi: "system_v",
    };
    /// `aarch64-apple-darwin`: a Mach-O object.
    pub const MACOS_ARM64: Self = Self {
        triple: "aarch64-apple-darwin",
        format: ObjectFormat::MachO,
        architecture: Architecture::Aarch64,
        abi: "apple_aarch64",
    };

    /// The target named by `triple`.
    ///
    /// # Errors
    ///
    /// [`EmitError::UnsupportedTarget`] for any triple outside
    /// [`SUPPORTED_TRIPLES`].
    pub fn new(triple: &str) -> Result<Self, EmitError> {
        [Self::WINDOWS_X64, Self::LINUX_X64, Self::MACOS_ARM64]
            .into_iter()
            .find(|target| target.triple == triple)
            .ok_or_else(|| EmitError::UnsupportedTarget(triple.to_owned()))
    }

    /// The target of [`HOST_TRIPLE`], or nothing when the generator emits for no
    /// such target.
    #[must_use]
    pub fn host() -> Option<Self> {
        Self::new(HOST_TRIPLE).ok()
    }

    /// The container format of the object.
    #[must_use]
    pub const fn format(&self) -> ObjectFormat {
        self.format
    }

    /// The architecture of the code.
    #[must_use]
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }

    /// The calling convention of the bridge's routines and of the step
    /// functions: the C convention of the target, by Cranelift's name.
    #[must_use]
    pub const fn abi(&self) -> &'static str {
        self.abi
    }

    /// The triple.
    #[must_use]
    pub const fn triple(&self) -> &'static str {
        self.triple
    }

    /// The name of the CPU baseline the code is generated for: the
    /// architecture's own, since no feature beyond it is enabled.
    #[must_use]
    pub const fn baseline(&self) -> &'static str {
        self.architecture.baseline()
    }

    /// The Cranelift flags, as `(name, value)` pairs in the order they are set.
    #[must_use]
    pub const fn flags(&self) -> &'static [(&'static str, &'static str)] {
        FLAGS
    }

    pub(crate) fn isa(&self) -> Result<OwnedTargetIsa, EmitError> {
        let backend = |message: String| EmitError::Backend(message);
        let mut builder = settings::builder();
        for (name, value) in FLAGS {
            builder
                .set(name, value)
                .map_err(|error| backend(format!("flag `{name}`: {error}")))?;
        }
        let flags = Flags::new(builder);
        isa::lookup_by_name(self.triple)
            .map_err(|error| backend(format!("{}: {error}", self.triple)))?
            .finish(flags)
            .map_err(|error| backend(format!("{}: {error}", self.triple)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use cranelift_codegen::ir::Endianness;

    use super::*;

    /// The facts a target states are those of the ISA its triple names, so a
    /// profile cannot say one thing and the generator do another.
    #[test]
    fn a_target_states_the_facts_of_its_isa() {
        for triple in SUPPORTED_TRIPLES {
            let target = Target::new(triple).unwrap();
            let isa = target.isa().unwrap();
            assert_eq!(target.triple(), *triple);
            assert_eq!(target.abi(), isa.default_call_conv().to_string());
            assert_eq!(isa.pointer_bits(), 64);
            assert_eq!(isa.endianness(), Endianness::Little);
            let architecture = match target.architecture() {
                Architecture::X86_64 => "x86_64",
                Architecture::Aarch64 => "aarch64",
            };
            assert_eq!(isa.triple().architecture.to_string(), architecture);
            let format = match target.format() {
                ObjectFormat::Coff => "coff",
                ObjectFormat::Elf => "elf",
                ObjectFormat::MachO => "macho",
            };
            assert_eq!(isa.triple().binary_format.to_string(), format);
        }
    }

    /// Decision N38: every backend is named, so the machine that builds the
    /// generator does not decide what it emits.
    #[test]
    fn every_architecture_has_its_backend() {
        for triple in ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"] {
            assert!(isa::lookup_by_name(triple).is_ok(), "{triple}");
        }
    }
}
