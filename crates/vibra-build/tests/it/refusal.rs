//! The build reports the lowering's refusal of an unsupported `I32` literal
//! before writing either the work directory or the executable.

use vibra_build::{BuildError, Target, build_executable};
use vibra_ir::{CheckedModuleSet, CheckedProgram, ModuleSetParts, Type};
use vibra_lower::{LowerError, form};

use crate::fixtures::{function, int, signature};
use crate::unsupported::options;

/// `fn main() -> I32`, whose body is the literal `1`.
fn literal_program() -> CheckedProgram {
    let main = function("main", signature(Vec::new(), Type::I32), int(1), 0);
    let set = CheckedModuleSet::try_new(ModuleSetParts {
        functions: vec![main],
        ..ModuleSetParts::default()
    })
    .expect("a valid module set");
    CheckedProgram::for_entry(set, 0).expect("a valid entry")
}

#[test]
fn the_lowerings_refusal_is_the_builds_and_nothing_is_written() {
    let options = options(Target::WINDOWS_X64);
    let error = build_executable(&literal_program(), &options)
        .expect_err("no checked program lowers");
    // The host is asked first: only a Windows host reaches the lowering.
    if cfg!(windows) {
        assert!(
            matches!(
                &error,
                BuildError::Lower(LowerError::NotLowered(name)) if *name == form::OTHER_LITERAL
            ),
            "{error}"
        );
    } else {
        assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
    }
    assert!(!options.work_dir.exists());
    assert!(!options.output.exists());
}
