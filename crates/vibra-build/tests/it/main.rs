//! Tests of the build driver: discovery, the link command, the object of a
//! prepared target, the diagnostic of each failure, the unsupported-host
//! answer, and, in `linked` and `executable`, executables that are linked and
//! run.
//!
//! Run them with `cargo test --locked --offline -p vibra-build --all-targets`.
//! A test written with `on_each_target` is one test for each target, and prints
//! `NOT RUN` for those of other platforms.
//! Where there is a native target those two modules need the two runtime archives, which they fail
//! without, naming the command that builds the missing one.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

// Prepared targets, shared with the tests of `vibra-lower`.
#[allow(dead_code)]
#[path = "../../../vibra-lower/tests/support/targets.rs"]
mod targets;
// Bounded runs of a child process, shared with `vibra-conformance`, which
// depends on this crate.
#[allow(dead_code, unreachable_pub)]
#[path = "../../../vibra-conformance/src/process.rs"]
mod process;

mod adapters;
mod authority;
mod authority_startup;
mod command;
mod depth;
mod discovery;
mod executable;
#[allow(dead_code)]
#[path = "../../../vibra-ir/tests/it/fixtures.rs"]
mod fixtures;
mod guards;
mod identity;
mod image;
mod linked;
mod memory;
mod object;
mod on_target;
mod pair;
mod profile;
mod refusal;
mod root;
mod smoke;
mod tail_matrix;
mod tail_values;
// The programs of the tail matrix, stepped by the tests of `vibra-lower`.
#[allow(dead_code)]
#[path = "../../../vibra-lower/tests/support/tails.rs"]
mod tails;
mod unsupported;
