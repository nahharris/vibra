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
use vibra_ir::external::host::HostInterface;
use vibra_nexus_bridge::launch_data;

mod admitted;
mod clif;
mod determinism;
mod image;
mod macho;
mod object_shape;
mod programs;
mod routine_table;
mod totality;

/// The targets the generator emits for.
pub const TARGETS: [Target; 3] =
    [Target::WINDOWS_X64, Target::LINUX_X64, Target::MACOS_ARM64];

/// The CPU baseline the descriptor of an object for `target` names.
pub fn baseline(target: &Target) -> &'static [u8] {
    match target.triple() {
        "x86_64-pc-windows-msvc" | "x86_64-unknown-linux-gnu" => b"x86-64",
        "aarch64-apple-darwin" => b"aarch64",
        other => panic!("no baseline is written out for `{other}`"),
    }
}

/// A recipe and its identity: `sha256:` and the SHA-256 of the tag
/// `vibraRecipeIdentityV2`, a zero byte, and the recipe.
pub type Recipe = (&'static str, &'static str);

/// The process arguments.
pub const ARGS: Recipe = (
    "{provider = @host.env.args resource = {kind = @processArguments} after = []}",
    "sha256:6c9b772f5c276cbdcd2b000183d2e2c1253005bbad2a46a0dd7c2912e1d951cd",
);

/// The directory the first argument names, with the policy of a grant that
/// reads text files.
pub const NOTES: Recipe = (
    "{provider = @host.fs.directory resource = {kind = @argumentPath index = 0u64 source = @args} policy = {format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = \".txt\"}}} after = [@args]}",
    "sha256:5bca518b479510a4b35d6013234bb87fe657954c92175fdd87b127c7311f19df",
);

/// The roots of a ceiling of every interface of the registry, in the order a
/// record writes them.
fn every_interface() -> String {
    let bytes = record_under(&[], "");
    let (saved, _, _) = launch_data::decode(&bytes).expect("a launch record");
    let mut roots = HostInterface::ALL
        .map(|interface| {
            let seed =
                saved
                    .library
                    .seed(interface.module(), "@interface", interface.name());
            let path = interface.owner().path();
            (path.clone(), format!("{{path = {path} seed = \"{seed}\"}}"))
        })
        .to_vec();
    roots.sort();
    let roots = roots.into_iter().map(|(_, root)| root).collect::<Vec<_>>();
    roots.join(" ")
}

/// The bytes of the launch record of a target `@app` whose entry has
/// `leaves`, under a ceiling of every interface of the registry.
pub fn record(leaves: &[(&str, &str, bool, Recipe)]) -> Vec<u8> {
    record_under(leaves, &every_interface())
}

/// The bytes of the launch record of a target `@app` under the roots
/// `ceiling`, whose entry has `leaves`: for each its name, its operation
/// interface, whether it is optional, and its recipe.
fn record_under(leaves: &[(&str, &str, bool, Recipe)], ceiling: &str) -> Vec<u8> {
    let leaves = leaves
        .iter()
        .map(|(name, interface, optional, (recipe, identity))| {
            let recipe = recipe.replace('"', "\\\"");
            format!(
                "{{name = {name} operationInterface = {interface} optional = {optional} recipe = \"{recipe}\" recipeIdentity = \"{identity}\"}}"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{{format = @launchRecord.v1 target = @app targetOrigin = {{sourceId = \"project.vibon\" start = 80u64 end = 84u64}} revision = \"sha256:{}\" library = {{package = \"std\" version = \"0.0.2\"}} row = [] ceiling = [{ceiling}] leaves = [{leaves}]}}",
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
