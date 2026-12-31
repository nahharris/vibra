//! Launch records are data. Only the shared startup sequence may acquire a leaf.

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_host::broker::Context;
use vibra_host::launch::LaunchInputs;
use vibra_host::launch_data::{
    LaunchRecord, MAX_LEAVES, MAX_ORIGIN_BYTES, MAX_ORIGINS, MAX_RECORD_BYTES,
    RecordError, RecordedLeaf, decode, decode_origins, encode, encode_origins,
    origins_digest,
};
use vibra_host::policy::Policy;
use vibra_host::recipe::{
    self, BindingPlan, Leaf, Limits, PROVIDERS, Provider, Resource, ResourceKind,
    recipe_bytes, recipe_identity,
};
use vibra_host::startup::{
    self, AdmissionRefusal, EntryLeaf, EntryShape, RecordStatus, StartupRecord,
};
use vibra_host::trace::{StdlibIdentity, TraceHeader};
use vibra_host::world::{WorldDriver, decode_world};
use vibra_ir::external::host::HostInterface::{self, DirReadText, EnvReadArgs};
use vibra_ir::{Row, SourceOrigin};

use super::support::{entity, name, policy};

#[test]
fn recipe_decoder_requires_the_exact_canonical_bytes() {
    let limits = Limits {
        invocations: Some(0),
        input_bytes: Some(u64::MAX),
        output_bytes: Some(1),
    };
    let bytes = recipe_bytes(
        Provider::EnvVars,
        &Resource::VariableSet {
            names: vec!["a\"b".into(), "α".into()],
        },
        None,
        &limits,
        &[name("@x.y")],
    );
    let parts = recipe::decode(bytes.as_bytes()).unwrap();
    assert_eq!(parts.limits, limits);
    assert_eq!(parts.after, [name("@x.y")]);
    for bad in [
        bytes.replace("0u64", "0"),
        bytes.replace("1u64", "1u8"),
        bytes.replace("1u64", "18446744073709551616u64"),
        bytes.replace("α", "\\u{3B1}"),
        bytes.replace("names =", "extra = true names ="),
        bytes.replace("names =", "names = [] names ="),
        bytes.replace("names =", "other ="),
        bytes.replace("@host.env.vars", "@host.unknown"),
        bytes.replace("@variableSet", "@unknown"),
        bytes.replace("@x.y", "true"),
        bytes.replace("after =", " after ="),
        bytes.replace("provider =", "other ="),
        bytes.replace("limits =", "unknown ="),
        bytes.replace("after = [@x.y]", "after = [] extra = true"),
    ] {
        assert!(recipe::decode(bad.as_bytes()).is_err(), "{bad}");
    }
}

const PROJECT: &str = include_str!(
    "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree/project.vibon"
);
const REVISION: &str =
    "sha256:b23655b47b1f0bf35528fa9ea6fbf90bb01c6a27730a3fc9827be0cb455c7f0e";

fn origin() -> SourceOrigin {
    let start = PROJECT.find("@app").unwrap();
    SourceOrigin::new("project.vibon", ByteSpan::new(start, start + "@app".len()))
}

fn header() -> TraceHeader {
    TraceHeader {
        target: Some("@app".into()),
        revision: REVISION.into(),
        library: StdlibIdentity {
            package: "std".into(),
            version: "0.0.2".into(),
        },
    }
}

fn leaf(
    atom: &str,
    interface: HostInterface,
    provider: Provider,
    resource: Resource,
    policy: Option<Policy>,
    limits: Limits,
) -> Leaf {
    let after = resource.source().cloned().into_iter().collect::<Vec<_>>();
    Leaf {
        recipe_identity: recipe_identity(
            provider,
            &resource,
            policy.as_ref(),
            &limits,
            &after,
        ),
        name: name(atom),
        interface,
        optional: false,
        provider,
        resource,
        policy,
        limits,
        after,
        span: ByteSpan::new(0, 0),
    }
}

fn args() -> Leaf {
    leaf(
        "@args",
        EnvReadArgs,
        Provider::EnvArgs,
        Resource::ProcessArguments,
        None,
        Limits::default(),
    )
}

fn fixture() -> BindingPlan {
    let notes = leaf(
        "@notes",
        DirReadText,
        Provider::FsDirectory,
        Resource::ArgumentPath {
            index: 0,
            source: name("@args"),
        },
        Some(policy(
            r#"{kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = ".txt"}}"#,
        )),
        Limits::default(),
    );
    BindingPlan {
        target: "@app".into(),
        leaves: vec![args(), notes],
    }
}

fn shape(plan: &BindingPlan, row: Row) -> EntryShape {
    EntryShape {
        row,
        leaves: plan
            .leaves
            .iter()
            .map(|leaf| EntryLeaf {
                name: leaf.name.clone(),
                interface: leaf.interface,
                optional: leaf.optional,
            })
            .collect(),
    }
}

fn record(plan: &BindingPlan, shape: &EntryShape, ceiling: &Row) -> LaunchRecord {
    LaunchRecord::from_inputs(
        &LaunchInputs {
            plan,
            shape,
            ceiling,
            header: header(),
        },
        origin(),
    )
    .unwrap()
}

fn slice() -> (BindingPlan, EntryShape, Row) {
    let plan = fixture();
    let entry = shape(&plan, Row::new([entity(DirReadText)]).unwrap());
    let ceiling = Row::new([entity(EnvReadArgs), entity(DirReadText)]).unwrap();
    (plan, entry, ceiling)
}

#[test]
fn canonical_record_preserves_the_project_recipes_and_startup_order() {
    let (mut plan, entry, ceiling) = slice();
    for leaf in &mut plan.leaves {
        let recipe = RecordedLeaf::from(&*leaf).recipe;
        let offset = PROJECT.find(&recipe).unwrap();
        leaf.span = ByteSpan::new(offset, offset + recipe.len());
    }
    plan.leaves.reverse();
    let saved = record(&plan, &entry, &ceiling);
    assert_eq!(saved.leaves[0].name, name("@args"));
    assert_eq!(saved.leaves[1].name, name("@notes"));
    for leaf in &saved.leaves {
        assert!(PROJECT.contains(&format!("{} = {}", leaf.name, leaf.recipe)));
    }
    let expected = include_str!(
        "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/target-run.vibon"
    );
    assert!(expected.contains(&format!("revision = \"{}\"", saved.revision)));
    for root in saved.ceiling.roots() {
        assert!(expected.contains(&format!(
            "{{path = @{} seed = \"{}\"}}",
            root.path(),
            root.seed()
        )));
    }
    let bytes = encode(&saved);
    assert!(bytes.contains(&format!(
        "targetOrigin = {}",
        vibra_syntax::span_record("project.vibon", origin().span())
    )));
    assert!(bytes.ends_with("]}"));
    assert!(!bytes.contains(['\n', '\r']));
    let (_, restored, _) = decode(bytes.as_bytes()).unwrap();
    assert_eq!(restored.leaves.len(), plan.leaves.len());
    for (mut original, decoded) in plan.leaves.into_iter().rev().zip(restored.leaves) {
        assert_ne!(original.span, decoded.span);
        original.span = ByteSpan::new(0, 0);
        assert_eq!(original, decoded);
    }
    println!("{bytes}");
}

fn assert_roundtrip(
    plan: &BindingPlan,
    entry: &EntryShape,
    ceiling: &Row,
) -> LaunchRecord {
    plan.validate().unwrap();
    let saved = record(plan, entry, ceiling);
    let bytes = encode(&saved);
    let (read, rebuilt, shape) =
        decode(bytes.as_bytes()).expect("canonical launch record");
    assert_eq!(read.header(), header());
    assert_eq!(read.target_origin, origin());
    assert_eq!(&read.ceiling, ceiling);
    assert_eq!(&shape, entry);
    assert_eq!(&rebuilt, plan);
    assert_eq!(read, saved);
    assert_eq!(encode(&read), bytes);
    saved
}

fn roundtrip(leaves: Vec<Leaf>) -> LaunchRecord {
    let plan = BindingPlan {
        target: "@app".into(),
        leaves,
    };
    let row = Row::new(plan.leaves.iter().map(|leaf| entity(leaf.interface))).unwrap();
    assert_roundtrip(&plan, &shape(&plan, row.clone()), &row)
}

fn resources(kind: ResourceKind) -> (Vec<Leaf>, Resource) {
    let mut before = Vec::new();
    let resource = match kind {
        ResourceKind::FixedPath => Resource::FixedPath {
            path: "/data".into(),
        },
        ResourceKind::ArgumentPath => {
            before.push(args());
            Resource::ArgumentPath {
                index: 0,
                source: name("@args"),
            }
        }
        ResourceKind::VariablePath => {
            before.push(leaf(
                "@vars",
                HostInterface::EnvReadVar,
                Provider::EnvVars,
                Resource::VariableSet {
                    names: vec!["HOME".into()],
                },
                None,
                Limits::default(),
            ));
            Resource::VariablePath {
                name: "HOME".into(),
                source: name("@vars"),
            }
        }
        ResourceKind::VariableSet => Resource::VariableSet {
            names: vec!["HOME".into()],
        },
        ResourceKind::ProcessArguments => Resource::ProcessArguments,
        ResourceKind::ProcessStream => Resource::ProcessStream,
        ResourceKind::SystemClock => Resource::SystemClock,
        ResourceKind::SystemRandom => Resource::SystemRandom,
    };
    (before, resource)
}

// Change one byte of every field value under the original identity. This
// includes nested records and values that remain valid in their own right.
fn corrupt_fields(record: &LaunchRecord) {
    for (index, leaf) in record.leaves.iter().enumerate() {
        for (offset, _) in leaf.recipe.match_indices("= ") {
            let start = offset + 2;
            let mut changed = record.clone();
            changed.leaves[index]
                .recipe
                .replace_range(start..start + 1, "X");
            assert_eq!(
                decode(encode(&changed).as_bytes()).unwrap_err(),
                RecordError::Leaf(leaf.name.clone(), "recipeIdentity")
            );
        }
    }
}

/// `ATK-native-recipe-roundtrip` covers the fixture and the full issuer table.
#[test]
fn atk_native_recipe_roundtrip() {
    let (plan, entry, ceiling) = slice();
    corrupt_fields(&assert_roundtrip(&plan, &entry, &ceiling));
    let zero = roundtrip(vec![]);
    assert!(
        decode(
            encode(&zero)
                .replace("leaves = []", "leaves = {}")
                .as_bytes()
        )
        .is_err()
    );
    let mut checked = 0;
    for row in PROVIDERS {
        for &interface in row.grant_types {
            for &kind in row.resource_kinds {
                let (mut leaves, resource) = resources(kind);
                let scope = (row.provider == Provider::FsDirectory).then(||
                    policy(r#"{kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = ".txt"}}"#));
                let mut last = leaf(
                    "@notes",
                    interface,
                    row.provider,
                    resource,
                    scope,
                    Limits::default(),
                );
                last.optional = true;
                leaves.push(last);
                corrupt_fields(&roundtrip(leaves));
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 29);
    for mask in 0..8 {
        let limits = Limits {
            invocations: (mask & 1 != 0).then_some(0),
            input_bytes: (mask & 2 != 0).then_some(u64::MAX),
            output_bytes: (mask & 4 != 0).then_some(1),
        };
        let leaf = leaf(
            "@logs.reader",
            EnvReadArgs,
            Provider::EnvArgs,
            Resource::ProcessArguments,
            None,
            limits,
        );
        corrupt_fields(&roundtrip(vec![leaf]));
    }
}

#[test]
fn constraints_override_name_order_but_keep_the_written_after_list() {
    let mut first = args();
    first.name = name("@b");
    let mut second = args();
    second.name = name("@c");
    let mut last = args();
    last.name = name("@a");
    last.after = vec![second.name.clone(), first.name.clone()];
    last.recipe_identity = recipe_identity(
        last.provider,
        &last.resource,
        None,
        &last.limits,
        &last.after,
    );
    let mut saved = roundtrip(vec![first, second, last]);
    corrupt_fields(&saved);
    saved.leaves.rotate_right(1);
    let (read, plan, entry) = decode(encode(&saved).as_bytes()).unwrap();
    assert_eq!(read, saved);
    assert_eq!(entry.leaves[0].name, name("@a"));
    assert_eq!(plan.leaves[0].name, name("@b"));
    assert_eq!(plan.leaves[1].name, name("@c"));
    assert_eq!(plan.leaves[2].name, name("@a"));
    assert_eq!(plan.leaves[2].after, [name("@c"), name("@b")]);
}

fn directory(scope: Policy) -> Leaf {
    leaf(
        "@notes",
        DirReadText,
        Provider::FsDirectory,
        Resource::FixedPath {
            path: "a\"[\\]}β\n".into(),
        },
        Some(scope),
        Limits::default(),
    )
}

#[test]
fn policy_shapes_and_normal_form_boundaries() {
    let dir = |depth: &str| {
        format!(
            r#"{{kind = @directoryRule root = @notes prefix = ["b" "a"] depth = {depth} actions = [@stat @list]}}"#
        )
    };
    let file = |depth: &str, names: &str| {
        format!(
            "{{kind = @fileRule root = @notes prefix = [] depth = {depth} actions = [@read @replace @stat @create] names = {names}}}"
        )
    };
    for expression in [
        "{kind = @none}".into(),
        "{kind = @anyOf items = []}".into(),
        "{kind = @allOf items = []}".into(),
        dir("@self"),
        dir("@tree"),
        dir("@children"),
        file("@children", "{kind = @anyName}"),
        file("@tree", r#"{kind = @exact names = ["b" "a" "b"]}"#),
        file(
            "@tree",
            r#"{kind = @allOf items = [{kind = @suffix value = ".txt"} {kind = @anyOf items = [{kind = @suffix value = ".md"} {kind = @exact names = ["a.txt"]}]}]}"#,
        ),
        format!(
            "{{kind = @anyOf items = [{} {{kind = @allOf items = [{} {}]}}]}}",
            dir("@self"),
            dir("@tree"),
            file("@tree", "{kind = @anyName}")
        ),
    ] {
        corrupt_fields(&roundtrip(vec![directory(policy(&expression))]));
    }
    let names = (0..4090)
        .map(|i| format!("\"n{i}\""))
        .collect::<Vec<_>>()
        .join(" ");
    let wide = policy(&file(
        "@tree",
        &format!("{{kind = @exact names = [{names}]}}"),
    ));
    assert_eq!(wide.size().total, 4096);
    roundtrip(vec![directory(wide)]);
    let mut deep = dir("@self");
    for level in 1..64 {
        let op = if level % 2 == 0 { "@allOf" } else { "@anyOf" };
        deep = format!("{{kind = {op} items = [{} {deep}]}}", dir("@tree"));
    }
    let over = format!("{{kind = @anyOf items = [{} {deep}]}}", dir("@tree"));
    let mut invalid = saved_slice();
    let notes = &mut invalid.leaves[1];
    notes.recipe = format!(
        "{{provider = @host.fs.directory resource = {{kind = @fixedPath path = \"notes\"}} policy = {{format = @scopePolicy.v1 family = @filesystem expression = {over}}} after = []}}"
    );
    notes.recipe_identity = recipe::identity_of_bytes(notes.recipe.as_bytes());
    assert_eq!(
        decode(encode(&invalid).as_bytes()).unwrap_err(),
        RecordError::Recipe(name("@notes"))
    );
    let deep = policy(&deep);
    assert_eq!(deep.size().depth, 64);
    roundtrip(vec![directory(deep)]);
}

fn saved_slice() -> LaunchRecord {
    let (plan, entry, ceiling) = slice();
    record(&plan, &entry, &ceiling)
}

/// `ATK-native-launch-record-tampered` rejects a partial rewrite.
#[test]
fn atk_native_launch_record_tampered() {
    let saved = saved_slice();
    let bytes = encode(&saved);
    let changed = bytes.replace("index = 0", "index = 1");
    assert_eq!(
        decode(changed.as_bytes()).unwrap_err(),
        RecordError::Leaf(name("@notes"), "recipeIdentity")
    );
    let mut changed = saved.clone();
    // Preserve the digest grammar so a spelling check alone cannot catch it.
    let identity = &mut changed.leaves[0].recipe_identity;
    let other = if identity.ends_with('0') { "1" } else { "0" };
    identity.replace_range(identity.len() - 1.., other);
    assert_eq!(
        decode(encode(&changed).as_bytes()).unwrap_err(),
        RecordError::Leaf(name("@args"), "recipeIdentity")
    );
    changed = saved.clone();
    changed.leaves.push(saved.leaves[1].clone());
    assert_eq!(
        decode(encode(&changed).as_bytes()).unwrap_err(),
        RecordError::Leaf(name("@notes"), "name")
    );
    assert_eq!(
        decode(
            bytes
                .replace(
                    "operationInterface = @std.fs.DirReadText",
                    "operationInterface = @std.fs.DirReadTest"
                )
                .as_bytes()
        )
        .unwrap_err(),
        RecordError::Leaf(name("@notes"), "operationInterface")
    );
    for bad in [
        bytes[..bytes.len() - 1].to_owned(),
        format!("{bytes}x"),
        bytes.replacen("format = ", "format =  ", 1),
        bytes.replace("@launchRecord.v1", "@launchRecord.v2"),
        bytes.replace("target = @app ", ""),
        bytes.replace("target = @app", "target = @app extra = true"),
        bytes.replace("target = @app", "target = @app target = @app"),
        bytes.replace("optional = false ", ""),
        bytes.replace("recipe =", "extra = 1u64 recipe ="),
        bytes.replace("start = 86u64", "start = 86"),
        bytes.replace("start = 86u64", "start = 91u64"),
        bytes.replace(
            "std.fs.DirReadText seed =",
            "std.fs.DirReadText extra = true seed =",
        ),
        bytes.replace("version = \"0.0.2\"", "version = \"0.0.3\""),
    ] {
        assert_ne!(bad, bytes);
        assert!(
            matches!(decode(bad.as_bytes()), Err(RecordError::Field(_))),
            "{bad}"
        );
    }
    // A one-byte change in the name of any envelope or leaf field.
    for (offset, _) in bytes.match_indices("= ") {
        let mut bad = bytes.clone();
        bad.replace_range(offset - 1..offset, "X");
        assert!(decode(bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn envelope_before_any_recipe() {
    let mut saved = saved_slice();
    let mut last = RecordedLeaf::from(&args());
    last.name = name("@z");
    let valid = last.recipe_identity.clone();
    last.recipe_identity = saved.leaves[1].recipe_identity.clone();
    saved.leaves.push(last);
    let notes = &mut saved.leaves[1];
    notes.recipe = notes.recipe.replace("@scopePolicy.v1", "@scopePolicy.v2");
    notes.recipe_identity = recipe::identity_of_bytes(notes.recipe.as_bytes());
    // Even an earlier broken recipe must not hide a later identity fault.
    assert_eq!(
        decode(encode(&saved).as_bytes()).unwrap_err(),
        RecordError::Leaf(name("@z"), "recipeIdentity")
    );
    saved.leaves[2].recipe_identity = valid;
    assert_eq!(
        decode(encode(&saved).as_bytes()).unwrap_err(),
        RecordError::Recipe(name("@notes"))
    );
}

#[test]
fn a_whole_rewrite_decodes_the_new_recipe() {
    let mut saved = saved_slice();
    let notes = &mut saved.leaves[1];
    notes.recipe = notes.recipe.replace("index = 0", "index = 1");
    notes.recipe_identity = recipe::identity_of_bytes(notes.recipe.as_bytes());
    let recipe = notes.recipe.clone();
    let (_, plan, _) = decode(encode(&saved).as_bytes()).unwrap();
    assert_eq!(
        plan.leaves[1].resource,
        Resource::ArgumentPath {
            index: 1,
            source: name("@args")
        }
    );
    for invalid in [
        recipe.replace("@host.fs.directory", "@host.fs.unknown"),
        recipe.replace("1u64", "1"),
    ] {
        saved.leaves[1].recipe_identity = recipe::identity_of_bytes(invalid.as_bytes());
        saved.leaves[1].recipe = invalid;
        assert_eq!(
            decode(encode(&saved).as_bytes()).unwrap_err(),
            RecordError::Recipe(name("@notes"))
        );
    }
}

// A permutation changes the parameter order. Descriptor admission compares
// that shape with the entry and refuses the mismatch. The decoder has only
// the record, so it preserves the shape and derives the same startup plan.
#[test]
fn permuted_leaves_decode_to_a_different_shape_for_admission_to_refuse() {
    let (original, entry, _) = slice();
    let mut changed = saved_slice();
    changed.leaves.reverse();
    let bytes = encode(&changed);
    let (read, plan, shape) = decode(bytes.as_bytes()).unwrap();
    assert_eq!(encode(&read), bytes);
    assert_ne!(shape, entry);
    let mut permuted = entry;
    permuted.leaves.reverse();
    assert_eq!(shape, permuted);
    assert_eq!(plan, original);
}

fn start(
    plan: &BindingPlan,
    entry: &EntryShape,
    ceiling: &Row,
    header: TraceHeader,
    next_invocation: u64,
    events: usize,
) -> StartupRecord {
    let bytes = include_bytes!(
        "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/world.vibon"
    );
    let world = decode_world(Some("world.vibon"), bytes).unwrap();
    let mut driver = WorldDriver::new(&world);
    let admission = startup::admit(plan, entry, ceiling, &driver).unwrap();
    let mut cx = Context::new(&mut driver, header);
    let started = startup::start(admission, &mut cx);
    assert_eq!(started.record.status, RecordStatus::Acquired);
    assert_eq!(started.next_invocation, next_invocation);
    assert_eq!(started.record.events.len(), events);
    let record = started.record.clone();
    assert!(startup::release(started).failures.is_empty());
    record
}

#[test]
fn decoded_plan_starts_as_the_original() {
    let (plan, entry, ceiling) = slice();
    let original = start(&plan, &entry, &ceiling, header(), 2, 3);
    let (saved, plan, entry) = decode(encode(&saved_slice()).as_bytes()).unwrap();
    assert_eq!(
        start(&plan, &entry, &saved.ceiling, saved.header(), 2, 3),
        original
    );
}

#[test]
fn parameter_order_survives_while_startup_orders_independent_leaves_by_name() {
    let mut z = args();
    z.name = name("@z");
    let mut a = args();
    a.name = name("@a");
    a.optional = true;
    let mut original = BindingPlan {
        target: "@app".into(),
        leaves: vec![z, a],
    };
    let row = Row::new([entity(EnvReadArgs)]).unwrap();
    let entry = shape(&original, row.clone());
    let expected = start(&original, &entry, &row, header(), 1, 2);
    assert_eq!(expected.bindings[0].name, name("@a"));
    assert_eq!(expected.bindings[1].name, name("@z"));

    // The checked shape alone determines the stored order.
    let saved = record(&original, &entry, &row);
    original.leaves.reverse();
    assert_eq!(record(&original, &entry, &row), saved);
    assert_eq!(saved.leaves[0].name, name("@z"));
    assert_eq!(saved.leaves[1].name, name("@a"));
    let bytes = encode(&saved);
    assert!(bytes.find("name = @z").unwrap() < bytes.find("name = @a").unwrap());
    let (read, plan, decoded) = decode(bytes.as_bytes()).unwrap();
    assert_eq!(read, saved);
    assert_eq!(decoded, entry);
    assert_eq!(plan.leaves[0].name, name("@a"));
    assert_eq!(plan.leaves[1].name, name("@z"));
    assert_eq!(plan, original);
    assert_eq!(
        start(&plan, &decoded, &read.ceiling, read.header(), 1, 2),
        expected
    );
    assert_eq!(encode(&record(&plan, &decoded, &read.ceiling)), bytes);
}

#[test]
fn capture_requires_one_matching_binding_per_parameter() {
    let (plan, entry, ceiling) = slice();
    let capture = |plan, shape| {
        LaunchRecord::from_inputs(
            &LaunchInputs {
                plan,
                shape,
                ceiling: &ceiling,
                header: header(),
            },
            origin(),
        )
    };
    let mut duplicate = entry.clone();
    duplicate.leaves[0] = duplicate.leaves[1].clone();
    assert!(capture(&plan, &duplicate).is_err());
    let mut extra = plan.clone();
    extra.leaves.push(args());
    assert!(capture(&extra, &entry).is_err());
    let mut missing = plan.clone();
    missing.leaves.pop();
    assert!(capture(&missing, &entry).is_err());
    let mut wrong = entry.clone();
    wrong.leaves[0].optional = true;
    assert!(capture(&plan, &wrong).is_err());
    let mut wrong_type = entry.clone();
    wrong_type.leaves[0].interface = DirReadText;
    assert!(capture(&plan, &wrong_type).is_err());
}

/// The decoder holds each recipe to its spelling. An `after` that names no
/// leaf, or that closes a cycle, is a fault of the plan, so the decoded plan
/// has every leaf and startup admission refuses it, by the code it gives the
/// same plan anywhere else.
#[test]
fn missing_or_cyclic_dependencies_reach_startup_admission_with_every_leaf() {
    for (dependency, code) in [
        ("@missing", DiagnosticCode::GrantInvalidBinding),
        ("@notes", DiagnosticCode::GrantBindingCycle),
    ] {
        let mut saved = saved_slice();
        let args = &mut saved.leaves[0];
        args.recipe = args
            .recipe
            .replace("after = []", &format!("after = [{dependency}]"));
        args.recipe_identity = recipe::identity_of_bytes(args.recipe.as_bytes());
        let (read, plan, shape) = decode(encode(&saved).as_bytes()).unwrap();
        assert_eq!(read, saved, "{dependency}");
        let names = plan.leaves.iter().map(|leaf| leaf.name.as_str());
        assert!(names.eq(["@args", "@notes"]), "{dependency}");
        assert_eq!(plan.leaves[0].after, [name(dependency)]);

        let driver =
            WorldDriver::new(&decode_world(None, b"{format = @hostWorld.v2}").unwrap());
        let refusal = startup::admit(&plan, &shape, &read.ceiling, &driver)
            .expect_err("a plan with no order");
        assert!(
            matches!(refusal, AdmissionRefusal::InvalidPlan(_)),
            "{refusal:?}"
        );
        assert_eq!(refusal.code(), code, "{dependency}");
    }
}

/// 04 Targets: a leaf is "named by the parameter" and, in a record, by
/// "the parameter and the field", and of a reserved word 01 says: "None can be
/// declared or bound". A leaf of a launch record is refused for one, at every
/// position of its name, as the name of a target is.
#[test]
fn a_reserved_word_names_no_leaf() {
    let named = |atom: &str| {
        let mut saved = saved_slice();
        saved.leaves[1].name = name(atom);
        decode(encode(&saved).as_bytes()).map(|(read, _, _)| read == saved)
    };
    for good in ["@arguments", "@app.args", "@app.args.first", "@iffy"] {
        assert_eq!(named(good), Ok(true), "{good}");
    }
    for bad in ["@if", "@if.args", "@app.fn", "@app.match.args"] {
        assert_eq!(
            named(bad),
            Err(RecordError::Leaf(name(bad), "name")),
            "{bad}"
        );
    }
}

#[test]
fn bounds_before_allocation() {
    // VIBON lists have no count prefix. Neither a bare count nor a number
    // substituted for the list can ever be used as an allocation length.
    assert!(decode(b"4294967296").is_err());
    let mut saved = roundtrip(vec![]);
    let text = encode(&saved);
    assert!(
        decode(
            text.replace("leaves = []", "leaves = 4294967296u64")
                .as_bytes()
        )
        .is_err()
    );
    let padding = "x".repeat(MAX_RECORD_BYTES - text.len());
    saved.target_origin =
        SourceOrigin::new(format!("{padding}project.vibon"), origin().span());
    let bytes = encode(&saved);
    assert_eq!(bytes.len(), MAX_RECORD_BYTES);
    assert_eq!(decode(bytes.as_bytes()).unwrap().0, saved);
    let over = bytes.replace("project.vibon", "xproject.vibon");
    assert_eq!(over.len(), MAX_RECORD_BYTES + 1);
    assert_eq!(
        decode(over.as_bytes()).unwrap_err(),
        RecordError::Field("size")
    );

    let mut many = roundtrip(
        (0..MAX_LEAVES)
            .map(|i| Leaf {
                name: name(&format!("@a{i:05}")),
                ..args()
            })
            .collect(),
    );
    many.leaves.push(RecordedLeaf::from(&Leaf {
        name: name("@z"),
        ..args()
    }));
    assert_eq!(
        decode(encode(&many).as_bytes()).unwrap_err(),
        RecordError::Field("list length")
    );
    let valid = encode(&saved_slice());
    decode(valid.as_bytes()).unwrap();
    let deeper = valid.replace("optional = false", "optional = [false]");
    assert_eq!(
        decode(deeper.as_bytes()).unwrap_err(),
        RecordError::Field("nesting")
    );
}

fn row(source: &str, start: usize, end: usize) -> SourceOrigin {
    SourceOrigin::new(source, ByteSpan::new(start, end))
}

#[test]
fn an_origin_table_round_trips_in_the_order_of_its_rows() {
    let one = vec![row("src/app/main.vib", 3, 9)];
    let many = vec![
        row("src/app/main.vib", 20, 21),
        row("src/a\"b\\c.vib", 0, 0),
        row("src/app/main.vib", 3, 9),
        row("src/app/main.vib", 3, 9),
        row("src/é.vib", 1, 1 << 40),
    ];
    let mut reversed = many.clone();
    reversed.reverse();
    for table in [vec![], one.clone(), many.clone(), reversed.clone()] {
        let bytes = encode_origins(&table);
        assert_eq!(decode_origins(bytes.as_bytes()), Ok(table), "{bytes}");
    }
    assert_ne!(encode_origins(&many), encode_origins(&reversed));
    // The row is the span record `targetOrigin` holds.
    assert_eq!(
        encode_origins(&[]),
        "{format = @originTable.v1 origins = []}"
    );
    assert_eq!(
        encode_origins(&one),
        "{format = @originTable.v1 origins = [{sourceId = \"src/app/main.vib\" start = 3u64 end = 9u64}]}"
    );
    let saved = encode(&saved_slice());
    let table = encode_origins(&[origin()]);
    let span = &table[table.find('[').unwrap() + 1..table.find(']').unwrap()];
    assert!(saved.contains(&format!("targetOrigin = {span} ")), "{span}");
}

#[test]
fn origin_bytes_that_are_not_the_canonical_table_are_refused() {
    let bytes = encode_origins(&[row("a.vib", 3, 9), row("b.vib", 4, 5)]);
    for length in 0..bytes.len() {
        assert!(
            decode_origins(&bytes.as_bytes()[..length]).is_err(),
            "the first {length} bytes"
        );
    }
    for bad in [
        format!("{bytes} "),
        format!("{bytes}{bytes}"),
        bytes.replacen("format = ", "format =  ", 1),
        bytes.replace("@originTable.v1", "@originTable.v2"),
        bytes.replace("@originTable.v1", "@launchRecord.v1"),
        bytes.replace("origins =", "rows ="),
        bytes.replace("origins =", "extra = true origins ="),
        bytes.replace("3u64", "3"),
        bytes.replace("3u64", "03u64"),
        bytes.replace("3u64", "10u64"),
        bytes.replace("3u64", "18446744073709551616u64"),
        bytes.replace("start = 3u64 end = 9u64", "end = 9u64 start = 3u64"),
        bytes.replace("start = 3u64 ", ""),
        bytes.replace("start = 3u64", "start = 3u64 start = 3u64"),
        bytes.replace("\"a.vib\"", "\"\""),
        bytes.replace("\"a.vib\"", "\"\\u{61}.vib\""),
        bytes.replace("\"a.vib\"", "@a.vib"),
        bytes.replace("} {", "}  {"),
        bytes.replace("} {", "}{"),
    ] {
        assert_ne!(bad, bytes);
        assert!(decode_origins(bad.as_bytes()).is_err(), "{bad}");
    }
    let mut not_utf8 = bytes.clone().into_bytes();
    let at = bytes.find("a.vib").unwrap();
    not_utf8[at] = 0xFF;
    assert!(decode_origins(&not_utf8).is_err());
    assert_eq!(
        decode_origins(bytes.replace("3u64", "[3u64]").as_bytes()),
        Err(RecordError::Field("nesting"))
    );
}

#[test]
fn the_bounds_of_an_origin_table_are_checked_before_its_rows() {
    let full = vec![row("a", 0, 0); MAX_ORIGINS];
    assert_eq!(
        decode_origins(encode_origins(&full).as_bytes())
            .unwrap()
            .len(),
        MAX_ORIGINS
    );
    let over = vec![row("a", 0, 0); MAX_ORIGINS + 1];
    assert_eq!(
        decode_origins(encode_origins(&over).as_bytes()),
        Err(RecordError::Field("list length"))
    );
    let empty = encode_origins(&[row("", 0, 0)]).len();
    let widest = row(&"x".repeat(MAX_ORIGIN_BYTES - empty), 0, 0);
    let bytes = encode_origins(std::slice::from_ref(&widest));
    assert_eq!(bytes.len(), MAX_ORIGIN_BYTES);
    assert_eq!(decode_origins(bytes.as_bytes()), Ok(vec![widest]));
    assert_eq!(
        decode_origins(bytes.replacen('x', "xx", 1).as_bytes()),
        Err(RecordError::Field("size"))
    );
}

#[test]
fn the_origins_digest_is_the_sha256_of_the_bytes_alone() {
    // FIPS 180-4's examples: the digest has no tag and no prefix.
    for (bytes, digest) in [
        (
            "",
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc",
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
    ] {
        assert_eq!(origins_digest(bytes.as_bytes()), digest);
    }
}

#[test]
fn no_ambient_read() {
    for source in [
        include_str!("../../src/recipe.rs"),
        include_str!("../../src/launch_data.rs"),
    ] {
        let code = source
            .lines()
            .map(|line| line.split("//").next().unwrap())
            .collect::<String>()
            .split_whitespace()
            .collect::<String>();
        for forbidden in [
            "std::env",
            "std::fs",
            "std::time",
            "std::process",
            "env::",
            "fs::",
            "File::",
            "OpenOptions",
            "SystemTime",
            "Instant::",
            "env!(",
            "include_str!",
            "include_bytes!",
            "getrandom",
            "Driver::",
            ".acquire(",
            ".host(",
        ] {
            assert!(!code.contains(forbidden), "ambient access via {forbidden}");
        }
    }
}
