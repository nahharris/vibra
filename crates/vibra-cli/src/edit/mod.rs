//! `vibra edit`: one module per subcommand, and [`mod@write`], the `--write`
//! path they share.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans". Each subcommand
//! plans its operation through the operation table of
//! `vibra_workspace::edit`, so a step fills its planner and its module and no
//! other file.

pub mod fix;
pub mod imports;
pub mod insert;
pub mod plan;
pub mod remove;
pub mod rename;
pub mod replace;
pub mod write;
