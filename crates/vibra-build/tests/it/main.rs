//! Tests of the build driver: discovery, the link command, the lowering's
//! refusal, the unsupported-host answer, and, in `linked`, executables that
//! are linked and run.
//!
//! Run them with `cargo test --locked --offline -p vibra-build --all-targets`.
//! On Windows `linked` needs the two runtime archives, which it fails without,
//! naming the command that builds the missing one.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

// The hand-built IR the tests of `vibra-ir` build on.
#[allow(dead_code)]
#[path = "../../../vibra-ir/tests/it/fixtures.rs"]
mod fixtures;

mod command;
mod discovery;
mod linked;
mod refusal;
mod unsupported;
