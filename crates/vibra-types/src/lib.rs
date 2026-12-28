//! The Vibra checker.
//!
//! This crate holds the embedded standard library and its loader
//! ([`load_stdlib`]): the `@stdlibManifest.v2` manifest, the digests of the
//! modules, the external declarations checked against the `@compiler`
//! registry, the nine language roles each claimed exactly once, and the
//! prelude. [`StdlibOverlay::embedded_unit`] hands the loaded library to
//! resolution as its embedded unit `@std`. The authority is `docs/spec`:
//! "Language core and standard
//! library" and "The prelude" of the type chapter, "The standard library" of
//! the programs chapter, and "Compiler intrinsic registry" and "External
//! providers" of the runtime chapter.
//!
//! # Position in the architecture
//!
//! The crate reads no file and no ambient state: the standard library is
//! embedded at build time and every input is bytes.

mod check;
mod stdlib;

pub use check::{
    ApplicationFact, ApplicationKind, BodyVerdict, COMPILE_TIME_REDUCTIONS,
    CheckResult, CheckedEdge, CheckedTest, DataReference, Dispatch, EdgeKind,
    EntryLeaf, EntrySignature, Fact, FactStatus, Facts, GrantShape, Identity,
    Interpretation, LeafType, NodeContext, NodeFact, NodeKey, NodeRole, Obligation,
    ObligationKind, ObligationStatus, PROOF_DERIVATIONS, PatternFact, PatternKind,
    RootError, RowEntry, Selection, TargetCheck, TargetEntry, WrittenImplementation,
    check_feedback, check_source, check_targets, check_workspace, interpret,
    interpret_program, without_facts,
};
pub use check::{
    AwaitFact, BodyEffects, BodyKind, CalleeKind, EffectWitness, HostOperation,
    WitnessHop,
};
pub use check::{CheckFallback, CheckReuse, CheckSession};

pub use stdlib::{
    LibraryNames, OverlayModule, PRELUDE, Role, STDLIB_UNIT, Stdlib, StdlibDeclaration,
    StdlibError, StdlibInputs, StdlibModule, StdlibOverlay, check_externals,
    declaration_identity, load_stdlib, load_stdlib_from, manifest_schema,
};
