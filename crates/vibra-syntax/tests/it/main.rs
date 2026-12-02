//! The `vibra-syntax` integration tests, one test target.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

mod support;

mod atom;
mod callable;
mod canonical;
mod data;
mod examples;
mod expr;
mod lexer;
mod nesting;
mod position;
mod schema;
mod slot;
mod source;
mod tree;
mod types;
