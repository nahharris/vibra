//! The `vibra-conformance` integration tests, one test target.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

mod support;
// The targets, shared with the tests of `vibra-lower`.
#[allow(dead_code)]
#[path = "../../../vibra-lower/tests/support/targets.rs"]
mod targets;

mod ambient_reads;
mod architecture_boundary;
mod build_manifest;
mod build_selection;
mod cache;
mod coverage;
mod deep_nesting;
mod diagnostic_registry;
mod differential;
mod driver;
mod effect_rows;
mod encoding_readback;
mod engine_reads;
mod engine_writes;
mod expression_root;
mod facts_cost;
mod generic_roots;
mod host_testing_feature;
mod host_transfer;
mod index_integrity;
mod interpret;
mod lowered_host;
mod lowered_plans;
mod manifest;
mod name_profile;
mod plan_ordinals;
mod process;
mod projection;
mod rules_directory;
mod runner;
mod spec_examples;
mod test_root;
mod test_root_callers;
