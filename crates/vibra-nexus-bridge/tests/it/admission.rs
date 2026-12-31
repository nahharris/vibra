//! Admission: a descriptor that fails is refused before any code runs or any
//! request is made of the host.

use std::collections::BTreeSet;

use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch::Ending;
use vibra_host::launch_data::{self, RecordedLeaf};
use vibra_host::recipe::{self, LeafName, PROVIDERS};
use vibra_ir::authority::Entered;
use vibra_ir::external::host::{HostInterface, host_row};
use vibra_ir::{EntityRef, Row};
use vibra_nexus::TypeNode;
use vibra_nexus::entry::EntryParam;
use vibra_nexus::types::{MAX_TYPE_DEPTH, form};
use vibra_nexus_bridge::{
    ADMISSION_FACTS, ARCHIVE_BASELINE, ARCHIVE_TRIPLE, Admitted, CONSTANT_BYTES,
    CONSTANT_STR, Exit, Fact, Generated, MAX_DATA_LEN, MAX_TABLE_LEN, Mismatch,
    Refusal, VibraConstant, VibraImplementation, VibraProgram, VibraTable, VibraType,
    admit, exit_status, launch_system,
};

use crate::fixture::{
    self, Fixture, Hold, node, optional, origin, record, recorded_leaf, required, steps,
};
use crate::launch::{Log, Script, launched_descriptor, profiles};

/// A program that runs when it is admitted: the demo.
fn demo() -> Fixture {
    fixture::demo(3, false)
}

/// Launches the fixture and checks everything every refusal shares.
fn refused(fixture: &Fixture) -> Refusal {
    refused_descriptor(&fixture.descriptor())
}
#[test]
fn a_program_built_for_another_abi_is_refused_by_the_launcher() {
    let mut program = demo();
    program.abi += 1;
    // The layout of another version may differ: nothing else is read.
    program.functions = vec![];
    assert_eq!(
        refused(&program),
        Refusal::Abi(Mismatch::new("the version", 29, 28))
    );
}

/// ABI 27 predates the origin argument on indirect calls.
const PREVIOUS_ABI: u32 = 27;

/// A descriptor of the previous ABI is refused before any code runs, whether
/// or not the rest of it would pass.
#[test]
fn the_previous_abi_is_refused_before_any_code_runs() {
    let refusal = Refusal::Abi(Mismatch::new("the version", 27, 28));
    // A whole program, which would run if it were admitted.
    let mut program = demo();
    program.abi = PREVIOUS_ABI;
    assert_eq!(refused(&program), refusal);
    // The layout of another version may differ: nothing else is read.
    program.functions = vec![];
    assert_eq!(refused(&program), refusal);
}

#[test]
fn a_program_naming_an_unknown_symbol_is_refused_by_the_launcher() {
    let unknown = |symbol: &str| {
        Refusal::Registry(Mismatch::new(
            "a required host symbol",
            format!("`{symbol}`"),
            "a symbol of the registry",
        ))
    };
    let program = demo().symbols(&["io.stdoutText", "net.connect"]);
    assert_eq!(refused(&program), unknown("net.connect"));
    // A symbol is a row of major 2 of the registry, by its spelling there.
    let program = demo().symbols(&["io.stdout-text"]);
    assert_eq!(refused(&program), unknown("io.stdout-text"));
}

/// A program that names rows of the registry is admitted and runs, and the
/// process's status is its code. A program refused for a row runs no step, and
/// its driver sees no call.
#[test]
fn an_admitted_program_runs_and_its_code_is_the_status() {
    for profile in profiles() {
        let names = ["io.stdoutText", "io.stdinText"];
        let program = fixture::entry_code(9).symbols(&names);
        let before = steps();
        // SAFETY: the fixture owns every table the descriptor addresses.
        let seen = unsafe {
            launched_descriptor(profile, &program.descriptor(), Script::Faithful)
        };
        let returned = Ending::Entered(Entered::Returned(9));
        assert_eq!(seen.exit, Exit::Launched(returned));
        assert_eq!(exit_status(&seen.exit), 9);
        assert!(seen.lines.is_empty(), "a return has no diagnostic");
        assert!(steps() > before);

        let refused = fixture::entry_code(9).symbols(&["io.stdoutText", "io.none"]);
        let before = steps();
        // SAFETY: as above.
        let seen = unsafe {
            launched_descriptor(profile, &refused.descriptor(), Script::Faithful)
        };
        assert!(matches!(seen.exit, Exit::Refused(_)), "{:?}", seen.exit);
        assert_eq!(
            exit_status(&seen.exit),
            RuntimeEnding::RefusedAdmission.status()
        );
        assert_eq!((seen.log.built, seen.log.calls), (0, 0));
        assert_eq!(steps(), before, "no step function was called");
    }
}
#[test]
fn a_registry_minor_above_the_runtimes_is_refused_by_the_launcher() {
    let mut program = demo();
    program.registry_minor = 99;
    assert_eq!(
        refused(&program),
        Refusal::Registry(Mismatch::new("the registry minor", 99, "at most 0"))
    );
}

/// The mismatch of a program whose tables are not well formed.
fn malformed(fixture: &Fixture) -> Mismatch {
    match refused(fixture) {
        Refusal::Counts(mismatch) => mismatch,
        other => panic!("expected a malformed table, got {other:?}"),
    }
}

#[test]
fn an_entry_out_of_range_is_refused() {
    let mut program = demo();
    program.entry = 3;
    assert_eq!(
        malformed(&program),
        Mismatch::new("the entry", "function 3", "a function below 3")
    );
}

/// An entry that takes an operand no leaf of the launch record fills, and one
/// that takes an environment, are no entry of the descriptor's shape.
#[test]
fn an_entry_taking_operands_is_refused() {
    let mut program = demo();
    program.entry = 1;
    assert_eq!(
        refused(&program),
        Refusal::EntryShape(Mismatch::new(
            "the entry",
            "a function that takes an environment",
            "a function that takes its leaves alone",
        ))
    );
    program.functions[1].env = 0;
    assert_eq!(
        refused(&program),
        Refusal::EntryShape(Mismatch::new("the parameter count of the entry", 1, 0))
    );
}

#[test]
fn an_initializer_out_of_range_or_taking_operands_is_refused() {
    let mut program = fixture::module_value();
    program.globals = vec![9];
    let what = "the initializer of module value 0";
    assert_eq!(
        malformed(&program),
        Mismatch::new(what, "function 9", "a function below 2")
    );
    let mut program = demo();
    program.globals = vec![1];
    let takes = Mismatch::new(
        what,
        "a function that takes operands",
        "a function that takes none",
    );
    assert_eq!(malformed(&program), takes);
    program.functions[1].params = 0;
    assert_eq!(malformed(&program), takes, "an environment is an operand");
}

#[test]
fn an_oversized_frame_is_refused() {
    let what = "the frame of function 1";
    let mut program = demo();
    program.functions[1].slots = vibra_nexus::MAX_FRAME_SLOTS + 1;
    assert_eq!(
        malformed(&program),
        Mismatch::new(what, "65537 slots", "at most 65536")
    );
    let mut program = demo();
    program.functions[1].slots = 1;
    assert_eq!(
        malformed(&program),
        Mismatch::new(what, "1 slots", "at least 2")
    );
}

#[test]
fn a_null_or_empty_function_table_is_refused() {
    let program = demo();
    let mut descriptor = program.descriptor();
    let what = "the function table";
    descriptor.functions = VibraTable::EMPTY;
    descriptor.function_count = 0;
    assert_eq!(
        refused_descriptor(&descriptor),
        Refusal::Counts(Mismatch::new(what, "0 elements", "a function"))
    );
    descriptor.functions = VibraTable {
        ptr: std::ptr::null(),
        len: 3,
    };
    descriptor.function_count = 3;
    assert_eq!(
        refused_descriptor(&descriptor),
        Refusal::Counts(Mismatch::new(
            what,
            "a null address of 3 elements",
            "an address"
        ))
    );
    descriptor.functions.len = u64::MAX;
    descriptor.function_count = u64::MAX;
    assert_eq!(
        refused_descriptor(&descriptor),
        Refusal::Counts(Mismatch::new(
            what,
            "18446744073709551615 elements",
            "at most 16777216"
        ))
    );
}

/// As [`refused`], for a descriptor edited after it was built: no profile of
/// the launcher builds a driver for it or runs a step of it, each writes the
/// one line of the diagnostic of an artifact the runtime cannot admit, and the
/// status is that of a refused descriptor.
fn refused_descriptor(descriptor: *const VibraProgram) -> Refusal {
    let mut answers = Vec::new();
    let mut reported = Vec::new();
    for profile in profiles() {
        // SAFETY: the descriptors these tests pass address the tables of a
        // fixture that outlives the call, or tables admission refuses by their
        // length or their address before it reads them, or they are of another
        // version, of which admission reads the version alone.
        let seen =
            unsafe { launched_descriptor(profile, descriptor, Script::Faithful) };
        assert_eq!(steps(), 0, "no step function was called");
        let Log { built, calls, .. } = seen.log;
        assert_eq!((built, calls), (0, 0), "no driver was built or called");
        assert_eq!((seen.stdout.as_str(), seen.counters), ("", None));
        assert_eq!(
            exit_status(&seen.exit),
            RuntimeEnding::RefusedAdmission.status()
        );
        let Exit::Refused(refusal) = seen.exit else {
            panic!("expected a refusal, got {:?}", seen.exit);
        };
        let code = DiagnosticCode::ToolIncompatibleArtifact.as_atom();
        let line = format!("{code} {refusal}");
        assert_eq!(seen.lines, [line.as_str()]);
        reported.push(line);
        answers.push(refusal);
    }

    // The function the process entry calls answers the same.
    let mut stderr = Vec::new();
    // SAFETY: as above.
    let status = unsafe { launch_system(descriptor, Vec::new, &mut stderr) };
    assert_eq!(status, RuntimeEnding::RefusedAdmission.status());
    let stderr = String::from_utf8(stderr).unwrap();
    assert_eq!(steps(), 0);
    for line in &reported {
        assert_eq!(stderr, format!("{line}\n"));
    }
    let refusal = answers.pop().expect("a profile");
    assert!(answers.iter().all(|answer| *answer == refusal));
    refusal
}
#[test]
fn a_function_without_a_step_or_with_a_bad_environment_flag_is_refused() {
    let mut program = demo();
    program.functions[2].step = None;
    assert_eq!(
        malformed(&program),
        Mismatch::new("the step of function 2", "a null address", "an address")
    );
    let mut program = demo();
    program.functions[2].env = 2;
    assert_eq!(
        malformed(&program),
        Mismatch::new("the environment flag of function 2", 2, "0 or 1")
    );
    let mut program = demo();
    program.functions[2].blocks = 0;
    assert_eq!(
        malformed(&program),
        Mismatch::new("the blocks of function 2", 0, "at least 1")
    );
}

static NOT_UTF8: [u8; 2] = [0xFF, 0xFE];

#[test]
fn constants_symbols_and_origins_are_validated() {
    let constant = |kind: u32, reserved: u32, data: VibraTable<u8>| {
        let mut program = demo();
        program.constants = vec![VibraConstant {
            kind,
            reserved,
            data,
        }];
        malformed(&program)
    };
    assert_eq!(
        constant(9, 0, VibraTable::EMPTY),
        Mismatch::new(
            "the kind of constant 0",
            9,
            "the kind of a string, an atom, or bytes"
        )
    );
    assert_eq!(
        constant(CONSTANT_BYTES, 7, VibraTable::EMPTY),
        Mismatch::new("the reserved field of constant 0", 7, 0)
    );
    let not_utf8 =
        |what: &str| Mismatch::new(what, "bytes that are not UTF-8", "UTF-8 text");
    assert_eq!(
        constant(CONSTANT_STR, 0, VibraTable::new(&NOT_UTF8)),
        not_utf8("the data of constant 0")
    );

    // An origin that ends before it starts.
    let mut program = demo().origins(&[origin("app/main.vib", 2, 2)]);
    let table = String::from_utf8(program.origins.clone()).unwrap();
    program.origins = table.replace("end = 2u64", "end = 1u64").into_bytes();
    assert_ne!(program.origins, table.as_bytes());
    program.origins_digest = launch_data::origins_digest(&program.origins);
    let backwards = Refusal::Origins(Mismatch::new(
        "the origin table",
        "bytes whose origins is rejected",
        "a canonical origin table",
    ));
    assert_eq!(refused(&program), backwards);

    let mut program = demo();
    program.symbols = vec![VibraTable::new(&NOT_UTF8)];
    assert_eq!(
        refused(&program),
        Refusal::Registry(not_utf8("host symbol 0"))
    );
}

// -- the facts -----------------------------------------------------------------

/// The facts admission checks, in their order, by the names a refusal gives
/// them.
pub const FACTS: [(&str, Fact); 10] = [
    ("runtime ABI", Fact::Abi),
    ("registry", Fact::Registry),
    ("function and block counts", Fact::Counts),
    ("type table", Fact::Types),
    ("implementation table", Fact::Implementations),
    ("target and CPU profile", Fact::Target),
    ("source-origin mapping", Fact::Origins),
    ("launch record", Fact::LaunchRecord),
    ("binding policy requirements", Fact::Policy),
    ("entry's shape", Fact::EntryShape),
];

/// The facts of [`FACTS`] that no element of `list` is.
fn without_a_row(list: &[Fact]) -> Vec<&'static str> {
    FACTS
        .iter()
        .filter(|(_, fact)| !list.contains(fact))
        .map(|(name, _)| *name)
        .collect()
}

/// The node of `I32` at the start of a table.
const I32_NODE: VibraType = node(form::I32, 0, 0, 0);

/// `I32` under `lists` nested lists.
fn chain(lists: u32) -> (Vec<VibraType>, Vec<u32>) {
    let mut nodes = vec![I32_NODE];
    let mut components = Vec::new();
    for below in 0..lists {
        nodes.push(node(form::LIST, 0, below, 1));
        components.push(below);
    }
    (nodes, components)
}

/// A program with something of every fact: it names symbols, and it has a
/// constant, the types `I32`, `List(I32)` and `{I32 List(I32)}`, origins, and
/// two leaves, the second optional.
pub fn whole() -> Fixture {
    let mut fixture = fixture::two(0)
        .symbols(&["env.readArgs", "io.stdoutText"])
        .origins(&[origin("app/main.vib", 3, 9), origin("app/main.vib", 20, 21)]);
    fixture.constants = vec![fixture::text(CONSTANT_STR, "text")];
    fixture.types = vec![
        I32_NODE,
        node(form::LIST, 0, 0, 1),
        node(form::TUPLE, 2, 1, 2),
    ];
    fixture.type_components = vec![0, 0, 1];
    fixture
}

/// A row of interface 0 for the receiver key `receiver`, open in `binders`,
/// with `members` members and no other word, whose words start at 0.
fn implementation(receiver: u32, binders: u32, members: u32) -> VibraImplementation {
    VibraImplementation {
        interface: 0,
        binders,
        receiver,
        first: 0,
        arguments: 0,
        choices: 0,
        members,
        reserved: 0,
    }
}

/// A row the runtime matches is admitted: its words are copied, and each
/// entry takes the frame and the operand count of its function.
#[test]
fn an_implementation_table_is_admitted_with_its_entries() {
    let mut fixture = whole();
    let mut entry = fixture.functions[0];
    (entry.slots, entry.params, entry.env, entry.blocks) = (1, 0, 1, 1);
    fixture.functions.push(entry);
    // `Read(List(I32))` of `I32`, whose choice is `(List(I32), List(I32))`.
    fixture.implementations = vec![VibraImplementation {
        arguments: 1,
        choices: 1,
        ..implementation(0, 0, 1)
    }];
    fixture.implementation_words = vec![1, 2, 0, 1];
    let admitted = admitted(&fixture);
    let rows = admitted.implementations().rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].arguments.as_slice(), rows[0].choices.as_slice()),
        (&[1][..], &[2][..])
    );
    assert_eq!(
        rows[0].members,
        [vibra_nexus::select::Member {
            member: 0,
            function: 1,
            slots: 1,
            params: 0,
        }]
    );
}

/// The leaf `@notes` bound by `recipe`, whose identity is the recipe's own.
fn notes(recipe: &str) -> RecordedLeaf {
    RecordedLeaf {
        name: LeafName::new("@notes"),
        interface: HostInterface::DirReadText,
        optional: false,
        recipe: recipe.to_owned(),
        recipe_identity: recipe::identity_of_bytes(recipe.as_bytes()),
    }
}

/// A recipe the broker decodes, with a policy.
const NOTES: &str = "{provider = @host.fs.directory resource = {kind = @fixedPath path = \"/notes\"} policy = {format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = \".txt\"}}} after = []}";

/// The bytes of a launch record whose one leaf is bound by `recipe`.
fn record_of(recipe: &str) -> Vec<u8> {
    launch_data::encode(&record(vec![notes(recipe)])).into_bytes()
}

/// The bytes of the launch record of [`whole`], with `recipe` as the recipe
/// of its first leaf.
fn whole_record(recipe: &str) -> Vec<u8> {
    let first = RecordedLeaf {
        name: LeafName::new("@dir"),
        ..notes(recipe)
    };
    let saved = record(vec![first, recorded_leaf("@log", true)]);
    launch_data::encode(&saved).into_bytes()
}

/// The bytes of the launch record of [`whole`] whose first leaf is a directory
/// the first argument names, which startup reads through `@log`.
fn whole_with_a_startup_read() -> Vec<u8> {
    whole_record(
        &NOTES
            .replace(
                "{kind = @fixedPath path = \"/notes\"}",
                "{kind = @argumentPath index = 0u64 source = @log}",
            )
            .replace("after: []", "after = [@log]"),
    )
}

/// The bytes of the launch record of [`whole`] under a ceiling of `interfaces`.
fn whole_under(interfaces: &[HostInterface]) -> Vec<u8> {
    let mut saved = record(vec![
        recorded_leaf("@dir", false),
        recorded_leaf("@log", true),
    ]);
    saved.ceiling = Row::new(interfaces.iter().copied().map(fixture::root)).unwrap();
    launch_data::encode(&saved).into_bytes()
}

/// One way to break one fact.
pub type Break = (&'static str, fn(&mut Fixture));

/// The ways to break `fact` in [`whole`], each of which leaves the facts
/// before it as they were.
pub fn breaks(fact: Fact) -> Vec<Break> {
    match fact {
        Fact::Abi => vec![
            ("the next version", |it| it.abi += 1),
            ("the previous version", |it| it.abi = PREVIOUS_ABI),
            ("no version", |it| it.abi = 0),
        ],
        Fact::Registry => vec![
            ("the next major", |it| it.registry_major += 1),
            ("the previous major", |it| it.registry_major -= 1),
            ("a later minor", |it| it.registry_minor += 1),
            ("an unknown symbol", |it| {
                it.symbols[1] = VibraTable::new(b"net.connect");
            }),
            ("a symbol that is no text", |it| {
                it.symbols[0] = VibraTable::new(&NOT_UTF8);
            }),
        ],
        Fact::Counts => vec![
            ("a function too many", |it| it.function_count = Some(2)),
            ("a function too few", |it| it.function_count = Some(0)),
            ("a block too many", |it| it.block_count = Some(9)),
            ("a block too few", |it| it.block_count = Some(7)),
        ],
        Fact::Types => vec![
            ("a form no code names", |it| it.types[1].form = form::COUNT),
            ("a gap before a component list", |it| it.types[1].first = 1),
            ("a component list that overlaps", |it| it.types[2].first = 0),
            ("a count past the component table", |it| {
                it.types[2].count = 9;
            }),
            ("a component no node owns", |it| it.type_components.push(0)),
            ("a component that is its node", |it| {
                it.type_components[0] = 1;
            }),
            ("a component that follows its node", |it| {
                it.type_components[0] = 2;
            }),
            ("a component past the table", |it| {
                it.type_components[2] = 9;
            }),
            ("two equal nodes", |it| {
                it.types.push(node(form::I32, 0, 3, 0))
            }),
            ("a list of two components", |it| {
                it.types = vec![I32_NODE, node(form::LIST, 0, 0, 2)];
                it.type_components = vec![0, 0];
            }),
            ("a tuple whose head is not its count", |it| {
                it.types[2].head = 3;
            }),
            ("a scalar with a head", |it| it.types[0].head = 1),
            ("a parameter past the frame bound", |it| {
                it.types.push(node(form::PARAM, 65_536, 3, 0));
            }),
            ("one head row at two counts", |it| {
                it.types.push(node(form::RECORD, 0, 3, 1));
                it.types.push(node(form::RECORD, 0, 4, 2));
                it.type_components.extend([0, 0, 1]);
            }),
            ("one head row at two forms", |it| {
                it.types.push(node(form::ATOM_SINGLETON, 0, 3, 0));
                it.types.push(node(form::DECLARED, 0, 3, 0));
            }),
            ("65 levels", |it| {
                (it.types, it.type_components) = chain(MAX_TYPE_DEPTH);
            }),
        ],
        Fact::Implementations => vec![
            ("a reserved field that is not zero", |it| {
                it.implementations = vec![implementation(0, 0, 0)];
                it.implementations[0].reserved = 1;
            }),
            ("a row that does not start at its words", |it| {
                it.implementations = vec![implementation(0, 0, 0)];
                it.implementations[0].first = 1;
            }),
            ("a key past the word table", |it| {
                it.implementations = vec![implementation(0, 0, 0)];
                it.implementations[0].arguments = 1;
            }),
            ("a word no row owns", |it| {
                it.implementations = vec![implementation(0, 0, 0)];
                it.implementation_words = vec![0];
            }),
            ("a member that names no function", |it| {
                it.implementations = vec![implementation(0, 0, 1)];
                it.implementation_words = vec![0, 9];
            }),
            ("a member that takes no environment", |it| {
                it.implementations = vec![implementation(0, 0, 1)];
                it.implementation_words = vec![0, 0];
            }),
            ("a key past the type table", |it| {
                it.implementations = vec![implementation(9, 0, 0)];
            }),
            ("a key open in a binder the row lacks", |it| {
                it.types.push(node(form::PARAM, 0, 3, 0));
                it.implementations = vec![implementation(3, 0, 0)];
            }),
            ("a binder no key fixes", |it| {
                it.implementations = vec![implementation(0, 1, 0)];
            }),
        ],
        Fact::Target => vec![
            ("another triple", |it| {
                it.triple = "riscv64gc-unknown-none-elf".to_owned();
            }),
            ("no triple", |it| it.triple.clear()),
            ("another baseline", |it| it.baseline.push_str("-v4")),
            ("no baseline", |it| it.baseline.clear()),
        ],
        Fact::Origins => vec![
            ("another digest", |it| {
                it.origins_digest = launch_data::origins_digest(b"another table");
            }),
            ("no digest", |it| it.origins_digest.clear()),
            ("another table", |it| {
                let table = [origin("app/main.vib", 3, 8)];
                it.origins = launch_data::encode_origins(&table).into_bytes();
            }),
            ("bytes of their digest that do not decode", |it| {
                it.origins.push(b' ');
                it.origins_digest = launch_data::origins_digest(&it.origins);
            }),
            ("no bytes, of their digest", |it| {
                it.origins.clear();
                it.origins_digest = launch_data::origins_digest(&[]);
            }),
        ],
        Fact::LaunchRecord => vec![
            ("bytes that are not canonical", |it| {
                it.launch_record.push(b' ');
            }),
            ("no bytes", |it| it.launch_record.clear()),
            ("a record cut short", |it| {
                it.launch_record.pop();
            }),
            ("a recipe of another identity", |it| {
                let mut leaf = recorded_leaf("@dir", false);
                leaf.recipe_identity = notes(NOTES).recipe_identity;
                let saved = record(vec![leaf, recorded_leaf("@log", true)]);
                it.launch_record = launch_data::encode(&saved).into_bytes();
            }),
        ],
        Fact::Policy => vec![
            ("a policy of an unknown format", |it| {
                it.launch_record =
                    whole_record(&NOTES.replace("@scopePolicy.v1", "@scopePolicy.v2"));
            }),
            ("a provider the registry lacks", |it| {
                it.launch_record = whole_record(
                    &NOTES.replace("@host.fs.directory", "@host.fs.elsewhere"),
                );
            }),
            ("a startup operation that is not listed", |it| {
                it.symbols[0] = VibraTable::new(b"io.stdoutText");
                it.launch_record = whole_with_a_startup_read();
            }),
            ("a listed operation outside the ceiling", |it| {
                it.launch_record = whole_under(&[HostInterface::EnvReadArgs]);
            }),
            ("a list under an empty ceiling", |it| {
                it.launch_record = whole_under(&[]);
            }),
        ],
        Fact::EntryShape => vec![
            ("a leaf renamed", |it| {
                it.params[0].leaf = VibraTable::new(b"@other");
            }),
            ("a required leaf made optional", |it| {
                it.params[0].optional = 1;
                it.params[0].some = 1;
            }),
            ("an optional leaf made required", |it| {
                it.params[1].optional = 0;
                it.params[1].some = 0;
            }),
            ("a leaf missing", |it| {
                it.params.pop();
                it.functions[0].params = 1;
            }),
            ("an extra leaf", |it| {
                let mut row = it.params[0];
                row.leaf = VibraTable::new(b"@more");
                it.params.push(row);
                it.functions[0].params = 3;
                it.functions[0].slots = 3;
            }),
            ("the leaves in another order", |it| it.params.reverse()),
            ("an operand too few for the leaves", |it| {
                it.functions[0].params = 1;
            }),
        ],
    }
}

/// `ATK-native-admission-table`. 06 Native execution: "Before startup or any
/// program action, the runtime MUST check the runtime ABI; the registry major,
/// minor, and required symbols; the function and block counts; the entry's
/// shape; the identity of the source-origin mapping; the target and CPU
/// profile; and the driver and binding policy requirements." Each fact broken
/// alone is refused by its name.
#[test]
fn atk_native_admission_table() {
    admitted(&whole());
    // The record the binding policy rows change is admitted as it is: those
    // rows break that fact alone.
    let mut bound = whole();
    bound.launch_record = whole_record(NOTES);
    admitted(&bound);
    bound.launch_record = whole_with_a_startup_read();
    admitted(&bound);
    bound.launch_record =
        whole_under(&[HostInterface::EnvReadArgs, HostInterface::StdoutText]);
    admitted(&bound);
    assert_eq!(ADMISSION_FACTS, FACTS.map(|(_, fact)| fact));
    assert_eq!(without_a_row(&ADMISSION_FACTS), Vec::<&str>::new());
    // A list that lacks an element leaves a fact with no row.
    for (index, (name, _)) in FACTS.iter().enumerate() {
        let mut copy = ADMISSION_FACTS.to_vec();
        copy.remove(index);
        assert_eq!(without_a_row(&copy), [*name]);
    }
    for (name, fact) in FACTS {
        let ways = breaks(fact);
        assert!(!ways.is_empty(), "{name}");
        for (how, change) in ways {
            let mut fixture = whole();
            change(&mut fixture);
            let refusal = refused(&fixture);
            assert_eq!(refusal.fact(), fact, "{name}, {how}: {refusal}");
            let Mismatch {
                what,
                found,
                wanted,
            } = refusal.mismatch();
            assert_ne!(found, wanted, "{name}, {how}");
            assert_eq!(
                refusal.to_string(),
                format!("{name}: {what}: found {found}, wanted {wanted}"),
                "{how}"
            );
        }
    }
}

/// Admission "compares them in one order, stopping at the first mismatch":
/// two facts broken at once are refused as the earlier of the two, for every
/// pair and every way to break each.
#[test]
fn the_first_mismatch_is_the_earlier_fact() {
    for (index, (earlier, first)) in FACTS.into_iter().enumerate() {
        for (later, second) in FACTS.into_iter().skip(index + 1) {
            for (_, change_second) in breaks(second) {
                for (how, change_first) in breaks(first) {
                    let mut fixture = whole();
                    change_second(&mut fixture);
                    change_first(&mut fixture);
                    assert_eq!(
                        refused(&fixture).fact(),
                        first,
                        "{earlier} ({how}) and {later}"
                    );
                }
            }
        }
    }
}

/// The values a refusal shows are the descriptor's and the runtime's.
#[test]
fn a_refusal_shows_the_value_found_and_the_value_wanted() {
    let shown = |change: fn(&mut Fixture)| {
        let mut fixture = whole();
        change(&mut fixture);
        refused(&fixture)
    };
    assert_eq!(
        shown(|it| it.registry_major = 1),
        Refusal::Registry(Mismatch::new("the registry major", 1, 2))
    );
    assert_eq!(
        shown(|it| it.function_count = Some(2)),
        Refusal::Counts(Mismatch::new("the function count", 2, 1))
    );
    assert_eq!(
        shown(|it| it.block_count = Some(9)),
        Refusal::Counts(Mismatch::new("the block count", 9, 8))
    );
    assert_eq!(
        shown(|it| it.triple = "sparc-sun-solaris".to_owned()),
        Refusal::Target(Mismatch::new(
            "the target triple",
            "sparc-sun-solaris",
            ARCHIVE_TRIPLE
        ))
    );
    assert_eq!(
        shown(|it| it.baseline = "x86-64-v4".to_owned()),
        Refusal::Target(Mismatch::new(
            "the CPU baseline",
            "x86-64-v4",
            ARCHIVE_BASELINE
        ))
    );
    // The SHA-256 of no bytes, from FIPS 180-4.
    let none =
        "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    let table = launch_data::encode_origins(&[
        origin("app/main.vib", 3, 9),
        origin("app/main.vib", 20, 21),
    ]);
    assert_eq!(
        shown(|it| it.origins_digest = launch_data::origins_digest(&[])),
        Refusal::Origins(Mismatch::new(
            "the digest of the origin table",
            none,
            launch_data::origins_digest(table.as_bytes()),
        ))
    );
}

/// A policy of an unknown format and a provider the registry lacks are refused
/// as the binding policy requirements, before a driver exists: [`refused`]
/// holds that no step ran and that the host was asked nothing, and the source
/// of admission names no provider and no driver type.
#[test]
fn a_recipe_the_broker_cannot_decode_is_refused_before_any_driver() {
    let with = |recipe: &str| {
        let mut fixture = fixture::holds(Hold::Released).leaves(&[required("@notes")]);
        fixture.launch_record = record_of(recipe);
        fixture
    };
    admitted(&with(NOTES));
    for bad in [
        NOTES.replace("@scopePolicy.v1", "@scopePolicy.v2"),
        NOTES.replace("@host.fs.directory", "@host.fs.elsewhere"),
    ] {
        assert_ne!(bad, NOTES);
        assert_eq!(
            refused(&with(&bad)),
            Refusal::Policy(Mismatch::new(
                "the recipe of `@notes`",
                "a recipe that does not decode",
                "a recipe of the registry with a policy the broker decodes",
            )),
            "{bad}"
        );
    }
    let source = include_str!("../../src/admission.rs");
    for row in PROVIDERS {
        let atom = row.provider.atom();
        assert!(!source.contains(atom), "admission names `{atom}`");
    }
    for name in ["Provider", "Driver", "@host."] {
        assert!(!source.contains(name), "admission names `{name}`");
    }
}

/// Every position of the entry's shape: a descriptor of no leaf, of one
/// required leaf, and of one optional leaf is admitted with the parameters it
/// carries, and refused when a leaf is renamed, changes its optionality, is
/// missing, or is one too many.
#[test]
fn the_entry_has_the_leaves_of_its_launch_record() {
    let shapes: [Vec<EntryParam>; 3] = [
        Vec::new(),
        vec![required("@dir")],
        vec![optional("@dir", 1, 0)],
    ];
    let program = |declared: &[EntryParam], recorded: &[EntryParam]| {
        let mut fixture = fixture::entry_code(0).leaves(recorded).params(declared);
        fixture.functions[0].params = u32::try_from(declared.len()).unwrap();
        fixture
    };
    let describe = |leaf: Option<&EntryParam>| match leaf {
        None => "no leaf".to_owned(),
        Some(EntryParam {
            leaf,
            optional: None,
        }) => format!("the required leaf `{leaf}`"),
        Some(EntryParam { leaf, .. }) => format!("the optional leaf `{leaf}`"),
    };
    let refuses = |declared: &[EntryParam], recorded: &[EntryParam], at: usize| {
        assert_eq!(
            refused(&program(declared, recorded)),
            Refusal::EntryShape(Mismatch::new(
                format!("parameter {at} of the entry"),
                describe(declared.get(at)),
                describe(recorded.get(at)),
            )),
            "{declared:?} against {recorded:?}"
        );
    };
    for shape in &shapes {
        let taken = admitted(&program(shape, shape));
        assert_eq!(taken.entry_params(), shape.as_slice());
        let decoded = taken
            .shape()
            .leaves
            .iter()
            .map(|leaf| (leaf.name.as_str(), leaf.optional))
            .collect::<Vec<_>>();
        let given = shape
            .iter()
            .map(|param| (param.leaf.as_str(), param.optional.is_some()))
            .collect::<Vec<_>>();
        assert_eq!(decoded, given);

        let mut more = shape.clone();
        more.push(required("@more"));
        refuses(&more, shape, shape.len());
        refuses(shape, &more, shape.len());
        if let Some(first) = shape.first() {
            let renamed = [EntryParam {
                leaf: "@other".to_owned(),
                ..first.clone()
            }];
            let turned = [EntryParam {
                optional: first.optional.map_or(Some((1, 0)), |_| None),
                ..first.clone()
            }];
            refuses(&renamed, shape, 0);
            refuses(&turned, shape, 0);
            refuses(&[], shape, 0);
        }
    }
}

/// A row of the parameter table that is neither a required leaf nor an
/// optional one is refused as the entry's shape.
#[test]
fn a_parameter_row_is_required_or_optional_and_nothing_else() {
    for (what, optional, some, none, reserved) in [
        ("a required leaf with `some`", 0, 1, 0, 0),
        ("a required leaf with `none`", 0, 0, 1, 0),
        ("an `Option` of one variant", 1, 1, 1, 0),
        ("an `Option` with a third variant", 1, 2, 0, 0),
        ("an `Option` whose `none` is past its end", 1, 0, 2, 0),
        ("an `Option` with no such variant", 1, u32::MAX, 0, 0),
        ("no optionality", 2, 1, 0, 0),
        ("a reserved field", 1, 1, 0, 1),
    ] {
        let mut fixture = whole();
        let row = &mut fixture.params[0];
        row.optional = optional;
        row.some = some;
        row.none = none;
        row.reserved = reserved;
        let Refusal::EntryShape(mismatch) = refused(&fixture) else {
            panic!("{what}");
        };
        assert_eq!(
            mismatch.found,
            format!(
                "optional {optional}, some {some}, none {none}, reserved {reserved}"
            ),
            "{what}"
        );
    }
    let mut fixture = whole();
    fixture.params[1].leaf = VibraTable::new(&NOT_UTF8);
    assert_eq!(refused(&fixture).fact(), Fact::EntryShape);
}

/// The admitted program of a fixture.
fn admitted(fixture: &Fixture) -> Admitted {
    // SAFETY: the fixture owns every table the descriptor addresses.
    unsafe { admit(&fixture.descriptor()) }.expect("an admissible program")
}

/// What an admitted program owns is what the record and the tables encode,
/// after the descriptor and its tables are gone.
#[test]
fn an_admitted_program_owns_what_its_descriptor_carried() {
    let owned = {
        let fixture = whole();
        admitted(&fixture)
    };
    let saved = record(vec![
        recorded_leaf("@dir", false),
        recorded_leaf("@log", true),
    ]);
    let bytes = launch_data::encode(&saved);
    let (_, plan, shape) = launch_data::decode(bytes.as_bytes()).unwrap();
    assert_eq!(plan.leaves.len(), 2);
    assert_eq!(owned.plan(), &plan);
    assert_eq!(owned.shape(), &shape);
    let decoded = owned.launch_record();
    assert_eq!(decoded, &saved);
    assert_eq!(decoded.ceiling, saved.ceiling);
    assert_eq!(decoded.header(), saved.header());
    assert_eq!(decoded.target_origin, origin("project.vibon", 80, 84));
    assert_eq!(
        owned.origins(),
        [origin("app/main.vib", 3, 9), origin("app/main.vib", 20, 21)]
    );
    assert_eq!(
        owned.entry_params(),
        [required("@dir"), optional("@log", 1, 0)]
    );
}

// -- the type table ------------------------------------------------------------

/// The refusal of [`whole`] with the type table `nodes` over `components`.
fn refused_types(nodes: Vec<VibraType>, components: Vec<u32>) -> Mismatch {
    let mut fixture = whole();
    fixture.types = nodes;
    fixture.type_components = components;
    match refused(&fixture) {
        Refusal::Types(mismatch) => mismatch,
        other => panic!("expected a refused type table, got {other:?}"),
    }
}

/// A type table that breaks a canonical rule is refused as the type table,
/// and the refusal names the node, the value found and the value wanted.
/// [`refused`] holds that no step ran, that no driver was built or called and
/// that nothing was written but the one line.
#[test]
fn a_type_table_that_is_not_canonical_is_refused_by_its_node() {
    let list = |first, count| node(form::LIST, 0, first, count);
    for (nodes, components, what, found, wanted) in [
        (
            vec![node(25, 0, 0, 0)],
            vec![],
            "the form of type 0",
            "25",
            "a code below 25",
        ),
        (
            vec![I32_NODE, list(1, 1)],
            vec![0, 0],
            "the first component of type 1",
            "1, which leaves a gap",
            "0",
        ),
        (
            vec![I32_NODE, list(0, 1), node(form::TUPLE, 1, 0, 1)],
            vec![0, 1],
            "the first component of type 2",
            "0, which overlaps the type before it",
            "1",
        ),
        (
            vec![I32_NODE, node(form::TUPLE, 3, 0, 3)],
            vec![0],
            "the component count of type 1",
            "3 from 0",
            "an end within the 1 components",
        ),
        (
            vec![I32_NODE],
            vec![0],
            "the component table",
            "1 components",
            "the 0 of its types",
        ),
        (
            vec![list(0, 1)],
            vec![0],
            "a component of type 0",
            "type 0",
            "a type below 0",
        ),
        (
            vec![list(0, 1), node(form::I32, 0, 1, 0)],
            vec![1],
            "a component of type 0",
            "type 1",
            "a type below 0",
        ),
        (
            vec![I32_NODE, list(0, 1)],
            vec![5],
            "a component of type 1",
            "type 5",
            "a type below 1",
        ),
        (
            vec![I32_NODE, list(0, 2)],
            vec![0, 0],
            "the component count of type 1",
            "2",
            "1",
        ),
        (
            vec![I32_NODE, node(form::TUPLE, 3, 0, 1)],
            vec![0],
            "the head of type 1",
            "3",
            "1",
        ),
        (
            vec![node(form::I32, 1, 0, 0)],
            vec![],
            "the head of type 0",
            "1",
            "0",
        ),
        (
            vec![node(form::PARAM, 65_536, 0, 0)],
            vec![],
            "the head of type 0",
            "65536",
            "a position below 65536",
        ),
        (
            vec![
                I32_NODE,
                node(form::RECORD, 7, 0, 2),
                node(form::RECORD, 7, 2, 1),
            ],
            vec![0, 0, 0],
            "head row 7 at type 2",
            "form 18 with 1 components",
            "form 18 with 2 components, as at type 1",
        ),
        (
            vec![I32_NODE, list(0, 1), node(form::I32, 0, 1, 0)],
            vec![0],
            "type 2",
            "a type equal to an earlier one",
            "a type of its own",
        ),
    ] {
        assert_eq!(
            refused_types(nodes, components),
            Mismatch::new(what, found, wanted),
            "{what}"
        );
    }
    let (nodes, components) = chain(MAX_TYPE_DEPTH);
    assert_eq!(
        refused_types(nodes, components),
        Mismatch::new("the nesting of type 64", "65 levels", "at most 64")
    );
}

/// What admission keeps of a type table is the table the object carried, node
/// for node, after the object's tables are gone. A program without a type
/// carries two empty tables and is admitted, and 64 levels are the limit.
#[test]
fn an_admitted_type_table_is_the_objects_node_for_node() {
    let rows = |fixture: &Fixture| -> Vec<TypeNode> {
        fixture
            .types
            .iter()
            .map(|row| TypeNode {
                form: row.form,
                head: row.head,
                first: row.first,
                count: row.count,
            })
            .collect()
    };
    let (owned, nodes, components) = {
        let fixture = whole();
        (
            admitted(&fixture),
            rows(&fixture),
            fixture.type_components.clone(),
        )
    };
    assert_eq!(owned.types().nodes(), nodes);
    assert_eq!(owned.types().component_table(), components);
    assert_eq!(owned.types().components(2), [0, 1]);

    let none = demo();
    assert!(none.types.is_empty() && none.type_components.is_empty());
    let descriptor = none.descriptor();
    assert_eq!(
        (descriptor.types.len, descriptor.type_components.len),
        (0, 0)
    );
    assert!(admitted(&none).types().is_empty());

    let mut deep = whole();
    (deep.types, deep.type_components) = chain(MAX_TYPE_DEPTH - 1);
    assert_eq!(admitted(&deep).types().len(), 64);
}

/// The run of an admitted program has the program's type table, and the
/// context it is entered in holds that table: `Run` installs it before the
/// first step.
#[test]
fn the_context_of_an_admitted_program_holds_its_type_table() {
    let mut fixture = fixture::entry_code(7);
    fixture.types = whole().types;
    fixture.type_components = whole().type_components;
    let table = admitted(&fixture).types().clone();
    assert_eq!(table.len(), 3);
    let code = Generated::new(admitted(&fixture));
    let run = code.entry(vibra_nexus::UNBOUNDED, fixture::LIMIT);
    assert_eq!(run.types, &table);
    let mut host = fixture::Refusing::default();
    let mut ctx = vibra_nexus::Context::new(run.limit, code.globals(), &mut host);
    assert!(ctx.types().is_empty());
    assert_eq!(run.enter_in(&mut ctx, &[]), Entered::Returned(7));
    assert_eq!(ctx.types(), &table);
}

/// A descriptor of the layout before this one, 96 bytes: the version, the
/// minor, the entry, the word that named a variant, and five tables.
#[repr(C, align(8))]
struct OldDescriptor {
    words: [u32; 4],
    tables: [VibraTable<u8>; 5],
}

/// 06 Native execution: "An old descriptor's guessed error-variant flag MUST
/// NOT decide how `ExitCode` behaves." A descriptor of the old layout is
/// refused by its version, whatever its flag, and no table of it is read: the
/// addresses here are no memory of the process. It is shorter than a
/// descriptor of this version, so it is passed by its address: no reference to
/// a [`VibraProgram`] may be formed at it.
#[test]
fn a_descriptor_of_the_old_layout_is_refused_by_its_version() {
    let nowhere = VibraTable {
        ptr: std::ptr::dangling::<u8>(),
        len: 8,
    };
    for flag in [0, 1, 2] {
        let old = OldDescriptor {
            words: [2, 0, 0, flag],
            tables: [nowhere; 5],
        };
        assert_eq!(size_of_val(&old), 96);
        assert_eq!(
            refused_descriptor(std::ptr::from_ref(&old).cast()),
            Refusal::Abi(Mismatch::new("the version", 2, 28)),
            "the flag {flag}"
        );
    }
}

// -- lengths before addresses --------------------------------------------------

/// A table a read of any element of which would leave the process's memory.
fn nowhere<T>(len: u64) -> VibraTable<T> {
    VibraTable {
        ptr: std::ptr::dangling(),
        len,
    }
}

/// A table of one element and no address.
fn null<T>() -> VibraTable<T> {
    VibraTable {
        ptr: std::ptr::null(),
        len: 1,
    }
}

/// No address of the descriptor is read before the length beside it is
/// checked: each table, in turn, has a length over its bound and an address
/// that is no memory of the process, and then a length and no address.
#[test]
fn a_length_is_checked_before_its_address_is_read() {
    type Change = fn(&mut VibraProgram);
    /// The bound of each table of rows and of each string.
    const ROWS: u64 = MAX_TABLE_LEN;
    const TEXT: u64 = MAX_DATA_LEN;
    /// The bounds of the decoders.
    const ORIGINS: u64 = 1 << 24;
    const RECORD: u64 = 1 << 20;
    const LEAVES: u64 = 1024;
    let positions: [(Fact, u64, Change, Change); 14] = [
        (
            Fact::Types,
            ROWS,
            |it| it.types = nowhere(ROWS + 1),
            |it| it.types = null(),
        ),
        (
            Fact::Types,
            ROWS,
            |it| it.type_components = nowhere(ROWS + 1),
            |it| it.type_components = null(),
        ),
        (
            Fact::Implementations,
            ROWS,
            |it| it.implementations = nowhere(ROWS + 1),
            |it| it.implementations = null(),
        ),
        (
            Fact::Implementations,
            ROWS,
            |it| it.implementation_words = nowhere(ROWS + 1),
            |it| it.implementation_words = null(),
        ),
        (
            Fact::Registry,
            ROWS,
            |it| it.symbols = nowhere(ROWS + 1),
            |it| it.symbols = null(),
        ),
        (
            Fact::Counts,
            ROWS,
            |it| {
                it.functions = nowhere(ROWS + 1);
                it.function_count = ROWS + 1;
            },
            |it| it.functions = null(),
        ),
        (
            Fact::Counts,
            ROWS,
            |it| it.globals = nowhere(ROWS + 1),
            |it| it.globals = null(),
        ),
        (
            Fact::Counts,
            ROWS,
            |it| it.constants = nowhere(ROWS + 1),
            |it| it.constants = null(),
        ),
        (
            Fact::Target,
            TEXT,
            |it| it.triple = nowhere(TEXT + 1),
            |it| it.triple = null(),
        ),
        (
            Fact::Target,
            TEXT,
            |it| it.baseline = nowhere(TEXT + 1),
            |it| it.baseline = null(),
        ),
        (
            Fact::Origins,
            TEXT,
            |it| it.origins_digest = nowhere(TEXT + 1),
            |it| it.origins_digest = null(),
        ),
        (
            Fact::Origins,
            ORIGINS,
            |it| it.origins = nowhere(ORIGINS + 1),
            |it| it.origins = null(),
        ),
        (
            Fact::LaunchRecord,
            RECORD,
            |it| it.launch_record = nowhere(RECORD + 1),
            |it| it.launch_record = null(),
        ),
        (
            Fact::EntryShape,
            LEAVES,
            |it| it.params = nowhere(LEAVES + 1),
            |it| it.params = null(),
        ),
    ];
    let fixture = whole();
    for (position, (fact, bound, over, without)) in positions.into_iter().enumerate() {
        let mut descriptor = fixture.descriptor();
        over(&mut descriptor);
        let refusal = refused_descriptor(&descriptor);
        assert_eq!(refusal.fact(), fact, "{position}: {refusal}");
        let Mismatch { found, wanted, .. } = refusal.mismatch();
        assert_eq!(*found, format!("{} elements", bound + 1), "{position}");
        assert_eq!(*wanted, format!("at most {bound}"), "{position}");

        let mut descriptor = fixture.descriptor();
        without(&mut descriptor);
        let refusal = refused_descriptor(&descriptor);
        assert_eq!(refusal.fact(), fact, "{position}: {refusal}");
        let found = &refusal.mismatch().found;
        assert_eq!(found, "a null address of 1 elements", "{position}");
    }

    // The strings the rows of a table address.
    let mut strings = whole();
    strings.symbols[0] = nowhere(u64::MAX);
    assert_eq!(refused(&strings).fact(), Fact::Registry);
    let mut strings = whole();
    strings.constants[0].data = nowhere(u64::MAX);
    assert_eq!(refused(&strings).fact(), Fact::Counts);
    let mut strings = whole();
    strings.params[0].leaf = nowhere(u64::MAX);
    assert_eq!(refused(&strings).fact(), Fact::EntryShape);

    // A count that exceeds its table is refused before the table is read.
    let mut counts = fixture.descriptor();
    counts.functions.ptr = std::ptr::dangling();
    counts.function_count += 1;
    assert_eq!(
        refused_descriptor(&counts),
        Refusal::Counts(Mismatch::new("the function count", 2, 1))
    );

    // An address that is not aligned for its rows.
    let mut crooked = fixture.descriptor();
    crooked.functions.ptr = crooked.functions.ptr.wrapping_byte_add(4);
    assert_eq!(
        refused_descriptor(&crooked),
        Refusal::Counts(Mismatch::new(
            "the function table",
            "a misaligned address",
            "an aligned address"
        ))
    );
}

// -- the fuzz ------------------------------------------------------------------

/// A generator of reproducible numbers (xorshift64*).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).unwrap()).unwrap()
    }

    /// Mostly one of the small values a descriptor holds, sometimes a bound
    /// or any value at all.
    fn word(&mut self) -> u32 {
        match self.below(4) {
            0 => u32::try_from(self.next() >> 32).unwrap(),
            1 => [65_536, 65_537, u32::MAX][self.below(3)],
            _ => u32::try_from(self.below(10)).unwrap(),
        }
    }

    /// Changes one byte of `bytes`, mostly to one a document spells.
    fn change(&mut self, bytes: &mut [u8]) {
        const SPELLED: &[u8] = b" 0123456789abcdefuv@.:{}[]\"";
        let at = self.below(bytes.len());
        bytes[at] = if self.below(4) == 0 {
            u8::try_from(self.below(256)).unwrap()
        } else {
            SPELLED[self.below(SPELLED.len())]
        };
    }

    /// Changes one byte of an ASCII text to another visible one.
    fn change_text(&mut self, text: &mut String) {
        let mut bytes = std::mem::take(text).into_bytes();
        let at = self.below(bytes.len());
        bytes[at] = b'!' + u8::try_from(self.below(90)).unwrap();
        *text = String::from_utf8(bytes).unwrap();
    }
}

/// An admitted program of three functions: the entry of two leaves, the
/// initializer of a module value, and one with an environment, which is the
/// entry of the one member of the one implementation. Its ceiling allows the
/// operations it lists, and one of those [`mutate`] lists instead.
fn fuzzed() -> Fixture {
    let mut fixture = whole();
    fixture.launch_record = whole_under(&[
        HostInterface::EnvReadArgs,
        HostInterface::StdoutText,
        HostInterface::StdinText,
    ]);
    let main = fixture.functions[0];
    let mut initializer = main;
    initializer.params = 0;
    let mut closure = initializer;
    closure.env = 1;
    fixture.functions = vec![main, initializer, closure];
    fixture.globals = vec![1];
    fixture.implementations = vec![implementation(0, 0, 1)];
    fixture.implementation_words = vec![0, 2];
    fixture
}

/// Changes one field of `fixture`, or one of a row, to a random value.
fn mutate(fixture: &mut Fixture, random: &mut Random) {
    const SYMBOLS: [&[u8]; 4] = [b"io.stdinText", b"fs.readText", b"io.stdin", b""];
    const LEAVES: [&[u8]; 4] = [b"@dir", b"@log", b"@di", b""];
    let word = random.word();
    match random.below(28) {
        0 => fixture.abi = word,
        1 => fixture.registry_major = word,
        2 => fixture.registry_minor = word,
        3 => fixture.entry = word,
        4 => fixture.function_count = Some(u64::from(word)),
        5 => fixture.block_count = Some(u64::from(word)),
        6 => random.change_text(&mut fixture.triple),
        7 => random.change_text(&mut fixture.baseline),
        8 => random.change_text(&mut fixture.origins_digest),
        9 => random.change(&mut fixture.origins),
        10..=12 => random.change(&mut fixture.launch_record),
        13 => {
            fixture.symbols[random.below(2)] =
                VibraTable::new(SYMBOLS[random.below(4)]);
        }
        14 => fixture.globals[0] = word,
        15 => fixture.constants[0].kind = word,
        16 => fixture.constants[0].reserved = word,
        17 => {
            fixture.params[random.below(2)].leaf =
                VibraTable::new(LEAVES[random.below(4)]);
        }
        18 => {
            let row = &mut fixture.params[random.below(2)];
            let fields = [
                &mut row.optional,
                &mut row.some,
                &mut row.none,
                &mut row.reserved,
            ];
            *fields.into_iter().nth(random.below(4)).unwrap() = word;
        }
        24 => {
            let row = &mut fixture.types[random.below(3)];
            let fields = [&mut row.form, &mut row.head, &mut row.first, &mut row.count];
            *fields.into_iter().nth(random.below(4)).unwrap() = word;
        }
        25 => fixture.type_components[random.below(3)] = word,
        26 => {
            let row = &mut fixture.implementations[0];
            let fields = [
                &mut row.interface,
                &mut row.binders,
                &mut row.receiver,
                &mut row.first,
                &mut row.arguments,
                &mut row.choices,
                &mut row.members,
                &mut row.reserved,
            ];
            *fields.into_iter().nth(random.below(8)).unwrap() = word;
        }
        27 => fixture.implementation_words[random.below(2)] = word,
        field => {
            let row = &mut fixture.functions[random.below(3)];
            match field {
                19 => row.step = None,
                20 => row.slots = word,
                21 => row.params = word,
                22 => row.env = word,
                _ => row.blocks = word,
            }
        }
    }
}

/// The text of a string of a live fixture.
fn text_of(table: &VibraTable<u8>) -> &str {
    let len = usize::try_from(table.len).unwrap();
    // SAFETY: the strings of these fixtures are live for the whole test: they
    // are static or owned by the fixture.
    let bytes = unsafe { std::slice::from_raw_parts(table.ptr, len) };
    std::str::from_utf8(bytes).unwrap()
}

/// Whether `nodes` over `components` is a type table, stated over the rows:
/// the lists tile the component table, every component is an earlier node,
/// each form has the count and the head it fixes, a head row has one form and
/// one count, no node nests past the limit, and no two nodes are equal.
fn types_hold(nodes: &[VibraType], components: &[u32]) -> bool {
    let mut next = 0_usize;
    let mut depths: Vec<u32> = Vec::new();
    let mut rows: Vec<(u32, u32, u32)> = Vec::new();
    let mut seen: Vec<(u32, u32, &[u32])> = Vec::new();
    for row in nodes {
        let (Ok(first), Ok(count)) =
            (usize::try_from(row.first), usize::try_from(row.count))
        else {
            return false;
        };
        let Some(list) = first
            .checked_add(count)
            .and_then(|end| components.get(first..end))
        else {
            return false;
        };
        if row.form > 24 || first != next {
            return false;
        }
        next += count;
        let mut depth = 1;
        for component in list {
            let below = usize::try_from(*component).ok();
            let Some(below) = below.and_then(|index| depths.get(index)) else {
                return false;
            };
            depth = depth.max(below + 1);
        }
        let headed = matches!(row.form, 15 | 18..=23);
        let count_holds = match row.form {
            16 | 21 => row.count == 1,
            17..=20 | 22 | 23 => true,
            _ => row.count == 0,
        };
        let head_holds = match row.form {
            17 => row.head == row.count,
            24 => row.head < 65_536,
            _ if headed => rows.iter().all(|(head, form, count)| {
                *head != row.head || (*form, *count) == (row.form, row.count)
            }),
            _ => row.head == 0,
        };
        let key = (row.form, row.head, list);
        if !count_holds || !head_holds || depth > 64 || seen.contains(&key) {
            return false;
        }
        if headed {
            rows.push((row.head, row.form, row.count));
        }
        seen.push(key);
        depths.push(depth);
    }
    next == components.len()
}

/// Whether the implementation table of `fixture` holds over its type table,
/// which holds: the rows tile the words, each member entry takes an
/// environment, each key and choice is a node of the table open in no more
/// than the row's binders, the keys fix every binder, and the members ascend.
fn implementations_hold(fixture: &Fixture) -> bool {
    let wide = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    let mut params: Vec<BTreeSet<u32>> = Vec::new();
    for row in &fixture.types {
        let mut reached = BTreeSet::new();
        if row.form == form::PARAM {
            reached.insert(row.head);
        }
        let list = &fixture.type_components[wide(row.first)..][..wide(row.count)];
        for component in list {
            reached.extend(params[wide(*component)].iter().copied());
        }
        params.push(reached);
    }
    let arity = |node: u32| {
        let reached = params.get(wide(node))?;
        Some(reached.last().map_or(0, |head| head.saturating_add(1)))
    };
    let words = &fixture.implementation_words;
    let mut next = 0_u64;
    for row in &fixture.implementations {
        if row.reserved != 0 || u64::from(row.first) != next {
            return false;
        }
        next += u64::from(row.arguments)
            + u64::from(row.choices)
            + 2 * u64::from(row.members);
        if next > u64::try_from(words.len()).unwrap() {
            return false;
        }
        let own = &words[wide(row.first)..usize::try_from(next).unwrap()];
        let (arguments, rest) = own.split_at(wide(row.arguments));
        let (choices, pairs) = rest.split_at(wide(row.choices));
        let entries = pairs.chunks_exact(2).all(|pair| {
            let function = fixture.functions.get(wide(pair[1]));
            function.is_some_and(|function| function.env == 1)
        });
        let keys = std::iter::once(row.receiver)
            .chain(arguments.iter().copied())
            .collect::<Vec<_>>();
        let nodes = keys
            .iter()
            .chain(choices)
            .all(|node| arity(*node).is_some_and(|arity| arity <= row.binders));
        if !entries || row.binders > 65_536 || !nodes {
            return false;
        }
        let fixed = keys
            .iter()
            .flat_map(|key| params[wide(*key)].iter().copied())
            .collect::<BTreeSet<_>>();
        let members = pairs
            .chunks_exact(2)
            .map(|pair| pair[0])
            .collect::<Vec<_>>();
        if (0..row.binders).any(|binder| !fixed.contains(&binder))
            || members.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return false;
        }
    }
    next == u64::try_from(words.len()).unwrap()
}

/// Whether every fact holds of `fixture`, stated over its fields.
fn every_fact_holds(fixture: &Fixture) -> bool {
    let row = |index: u32| {
        let index = usize::try_from(index).ok()?;
        fixture.functions.get(index)
    };
    let registry = fixture.registry_major == 2
        && fixture.registry_minor == 0
        && fixture
            .symbols
            .iter()
            .all(|name| host_row(text_of(name)).is_some());
    let blocks: u64 = fixture
        .functions
        .iter()
        .map(|row| u64::from(row.blocks))
        .sum();
    let functions = fixture.functions.iter().all(|row| {
        row.step.is_some()
            && row.env <= 1
            && row.blocks >= 1
            && row.slots <= 65_536
            && u64::from(row.params) + u64::from(row.env) <= u64::from(row.slots)
    });
    let counts = fixture.function_count.is_none_or(|count| count == 3)
        && fixture.block_count.is_none_or(|count| count == blocks)
        && functions
        && row(fixture.globals[0]).is_some_and(|row| row.params == 0 && row.env == 0)
        && fixture.constants[0].kind <= 2
        && fixture.constants[0].reserved == 0;
    let target =
        fixture.triple == ARCHIVE_TRIPLE && fixture.baseline == ARCHIVE_BASELINE;
    let origins = launch_data::origins_digest(&fixture.origins)
        == fixture.origins_digest
        && launch_data::decode_origins(&fixture.origins).is_ok();
    let Ok((record, plan, shape)) = launch_data::decode(&fixture.launch_record) else {
        return false;
    };
    let performed = plan.startup_operations().into_iter().all(|op| {
        let listed = |name| text_of(name) == op.symbol();
        fixture.symbols.iter().any(listed)
    });
    let allowed = fixture.symbols.iter().all(|name| {
        host_row(text_of(name)).is_some_and(|row| {
            let root = row.owner.owner().path();
            let allows = |it: &EntityRef| root == format!("@{}", it.path());
            record.ceiling.roots().iter().any(allows)
        })
    });
    let rows = fixture.params.iter().all(|row| {
        row.reserved == 0
            && match row.optional {
                0 => row.some == 0 && row.none == 0,
                1 => matches!((row.some, row.none), (0, 1) | (1, 0)),
                _ => false,
            }
    });
    let leaves = fixture
        .params
        .iter()
        .map(|row| (text_of(&row.leaf), row.optional == 1));
    let recorded = shape
        .leaves
        .iter()
        .map(|leaf| (leaf.name.as_str(), leaf.optional));
    let entry = row(fixture.entry).is_some_and(|row| row.params == 2 && row.env == 0);
    fixture.abi == 28
        && registry
        && counts
        && types_hold(&fixture.types, &fixture.type_components)
        && implementations_hold(fixture)
        && target
        && origins
        && performed
        && allowed
        && rows
        && leaves.eq(recorded)
        && entry
}

/// 07 Required implementation suites: admission is fuzzed. One random field
/// of an admitted descriptor is changed: the program is admitted exactly when
/// every fact still holds, and admission never panics.
#[test]
fn a_changed_descriptor_is_admitted_only_when_every_fact_holds() {
    admitted(&fuzzed());
    assert!(every_fact_holds(&fuzzed()));
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut taken = 0_u32;
    let mut facts = BTreeSet::new();
    for trial in 0..20_000 {
        let mut fixture = fuzzed();
        mutate(&mut fixture, &mut random);
        // SAFETY: the fixture owns every table the descriptor addresses.
        let answer = unsafe { admit(&fixture.descriptor()) };
        assert_eq!(
            answer.is_ok(),
            every_fact_holds(&fixture),
            "trial {trial}: {:?}",
            answer.err()
        );
        match answer {
            Ok(_) => taken += 1,
            Err(refusal) => {
                facts.insert(refusal.fact());
            }
        }
    }
    assert!((500..19_500).contains(&taken), "{taken} were admitted");
    // One change breaks every fact alone: that of the binding policy
    // requirements by a ceiling that no longer names the interface of a
    // listed operation, or by a listed operation the ceiling does not name.
    let reached = ADMISSION_FACTS.into_iter().collect::<BTreeSet<_>>();
    assert_eq!(facts, reached);
}
