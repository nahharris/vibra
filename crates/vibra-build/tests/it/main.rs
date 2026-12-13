//! Tests of the build driver that need no runtime archive and run no generated
//! code: discovery, the link command, the lowering's refusal, and the
//! unsupported-host answer. The tests that link and launch programs are
//! package X2-01's to rewrite on the new checked IR
//! (`docs/roadmap/nexus/x2-01-remainder.md`, ledger N30).
//!
//! Run them with `cargo test --locked --offline -p vibra-build --all-targets`.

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
mod refusal;
mod unsupported;
