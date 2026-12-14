//! Tests of the code generator: determinism, the symbols and relocations of
//! the object, the descriptor decoded back to the program and admitted, the
//! shape of the Cranelift IR, the routine table against the stepper's, and
//! totality over the kinds of the execution IR.
//!
//! No generated code is executed here: running it needs a linker and is the
//! work of the package after this one. Run these tests with
//! `cargo test --locked --offline -p vibra-codegen --test it`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs,
    unreachable_pub
)]

use vibra_codegen::{Inputs, Object, Target, emit};
use vibra_exec::{Program, verified};
use vibra_nexus_bridge::launch_data;

mod admitted;
mod clif;
mod determinism;
mod image;
mod object_shape;
mod programs;
mod routine_table;
mod totality;

/// Both targets the generator emits for.
pub const TARGETS: [Target; 2] = [Target::WINDOWS_X64, Target::LINUX_X64];

/// A recipe and its identity: `sha256:` and the SHA-256 of the tag
/// `vibraRecipeIdentityV2`, a zero byte, and the recipe.
pub type Recipe = (&'static str, &'static str);

/// The process arguments.
pub const ARGS: Recipe = (
    "{provider: @host.env.args resource: {kind: @processArguments} after: []}",
    "sha256:1da163cfe646db833307d96150a8d84b55afedc0fc64b1d877032060500275ff",
);

/// The directory the first argument names, with the policy of a grant that
/// reads text files.
pub const NOTES: Recipe = (
    "{provider: @host.fs.directory resource: {kind: @argumentPath index: 0u64 source: @args} policy: {format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: \".txt\"}}} after: [@args]}",
    "sha256:6b727fa409b44c5e10beac220765d1eb5dd3ca200bfbe4ec3bfb6d9ee4e6ce87",
);

/// The bytes of the launch record of a target `@app` whose entry has
/// `leaves`: for each its name, its operation interface, whether it is
/// optional, and its recipe.
pub fn record(leaves: &[(&str, &str, bool, Recipe)]) -> Vec<u8> {
    let leaves = leaves
        .iter()
        .map(|(name, interface, optional, (recipe, identity))| {
            let recipe = recipe.replace('"', "\\\"");
            format!(
                "{{name: {name} operationInterface: {interface} optional: {optional} recipe: \"{recipe}\" recipeIdentity: \"{identity}\"}}"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{{format: @launchRecord.v1 target: @app targetOrigin: {{sourceId: \"project.vibon\" start: 80u64 end: 84u64}} revision: \"sha256:{}\" library: {{package: \"std\" version: \"0.0.2\"}} row: [] ceiling: [] leaves: [{leaves}]}}",
        "0".repeat(64)
    )
    .into_bytes()
}

/// The inputs a caller states for `program`: its registry minor, its origins
/// with their digest, and a launch record that binds each of its leaves to the
/// process arguments.
pub fn inputs(program: &Program) -> Inputs {
    let leaves = program
        .entry_params
        .iter()
        .map(|param| {
            let optional = param.optional.is_some();
            (param.leaf.as_str(), "@std.env.EnvReadArgs", optional, ARGS)
        })
        .collect::<Vec<_>>();
    let origins = launch_data::encode_origins(&program.origins).into_bytes();
    Inputs {
        registry_minor: program.registry_minor(),
        symbols: program.host_symbols().into_iter().collect(),
        launch_record: record(&leaves),
        origins_digest: launch_data::origins_digest(&origins),
        origins,
    }
}

/// Emits `program` for `target`, after verifying it.
pub fn emitted(program: &Program, target: &Target) -> Object {
    let proof = verified(program).expect("a verified program");
    emit(proof, target, &inputs(program)).expect("an object")
}
