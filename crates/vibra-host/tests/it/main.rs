//! The `vibra-host` integration tests, one target: a module for each subject.
//!
//! Run them with `cargo test --locked -p vibra-host --test it`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used
)]

mod broker;
mod fs;
mod launch;
mod launch_data;
mod policy;
mod recipe;
mod root_data;
mod scripted;
mod startup;
mod support;
mod system;
mod test_world;
mod trace;
mod vectors;
mod world;
