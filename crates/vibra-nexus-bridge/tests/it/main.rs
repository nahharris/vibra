//! Tests of the bridge: the proof cases of the foundation driven through the
//! `nexus_*` routines by hand-written step functions (standing in for generated
//! code), admission, the launch of a program through each profile, the statuses
//! of its endings, and misuse.
//!
//! Run them with `cargo test --locked -p vibra-nexus-bridge --test it`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs,
    unreachable_pub
)]

mod admission;
mod boundary;
mod demo;
mod exit_codes;
mod fixture;
mod hygiene;
mod launch;
mod misuse;
mod ops;
mod root;
mod stepper;
mod sys;
mod tail_value;
