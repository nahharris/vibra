//! The `evidence` record of a build (`docs/spec/04-programs-and-packages.md`,
//! "Target evidence"), over the fixed tree of `build_identity`.

use std::collections::{BTreeMap, BTreeSet};

use vibra_workspace::approval::ApprovalStatus;
use vibra_workspace::identity::build::{BuildIdentity, build_identity};
use vibra_workspace::identity::identities;
use vibra_workspace::present::{approval_document, present};
use vibra_workspace::run::PreparedTarget;
use vibra_workspace::{
    Expectations, FieldSchema, RecordSchema, Schema, Slot, SourceSnapshot, TypedNode,
    check_snapshot, decode, resolve_input,
};

use crate::build_identity::{
    ARGUMENT, FIXED, MAIN, PROJECT, SOURCE, framed, hash, inputs, prepare,
};
use crate::support::{TempDir, capture};

/// One entry of `declarations`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Listed {
    path: String,
    seed: String,
    claim: Option<String>,
    witness: Option<String>,
}

/// An `evidence` record, read back under the chapter's closed schema.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Evidence {
    text: String,
    entry: String,
    declarations: Vec<Listed>,
    /// Each binding: its leaf, its recipe, and its policy.
    bindings: Vec<(String, String, Option<String>)>,
    /// The approval: its identity and its state.
    approval: Option<(String, String)>,
}

fn text(node: &TypedNode, field: &str) -> Option<String> {
    let value = node.get(field)?;
    value
        .as_str()
        .or_else(|| value.as_atom())
        .map(str::to_owned)
}

impl Evidence {
    /// Reads `record`, which is canonical: the bytes the schema writes back.
    fn read(record: String) -> Self {
        let required = FieldSchema::required;
        let optional = FieldSchema::optional;
        let of = |fields| Slot::Record(RecordSchema::new(fields));
        let string = || Slot::Str(None);
        let atom = || Slot::Atom(None);
        let schema = Schema::new(
            "@evidence.v1",
            vec![required(
                "evidence",
                of(vec![
                    required("entry", string()),
                    required(
                        "declarations",
                        Slot::list(of(vec![
                            required("path", atom()),
                            required("seed", string()),
                            optional("claim", string()),
                            optional("witness", string()),
                        ])),
                    ),
                    required(
                        "bindings",
                        Slot::list(of(vec![
                            required("leaf", atom()),
                            required("recipe", string()),
                            optional("policy", string()),
                        ])),
                    ),
                    optional(
                        "approval",
                        of(vec![
                            required("identity", string()),
                            required(
                                "state",
                                Slot::AtomOf(vec!["@current", "@stale"]),
                            ),
                        ]),
                    ),
                ]),
            )],
        );
        let document = format!("{{format: @evidence.v1 evidence: {record}}}");
        let (decoded, faults) = decode(&schema, None, document.as_bytes()).into_parts();
        let decoded = decoded.unwrap_or_else(|| panic!("{faults:?}\n{record}"));
        assert_eq!(decoded.canonical_bytes(), document);
        let root = decoded.root().get("evidence").expect("the record");
        let list = |field: &str| {
            root.get(field)
                .and_then(TypedNode::as_list)
                .expect("a list")
                .to_vec()
        };
        let declarations = list("declarations")
            .iter()
            .map(|item| Listed {
                path: text(item, "path").expect("a path"),
                seed: text(item, "seed").expect("a seed"),
                claim: text(item, "claim"),
                witness: text(item, "witness"),
            })
            .collect::<Vec<_>>();
        let found = Self {
            entry: text(root, "entry").expect("the entry"),
            bindings: list("bindings")
                .iter()
                .map(|item| {
                    (
                        text(item, "leaf").expect("a leaf"),
                        text(item, "recipe").expect("a recipe"),
                        text(item, "policy"),
                    )
                })
                .collect(),
            approval: root.get("approval").map(|approval| {
                (
                    text(approval, "identity").expect("an identity"),
                    text(approval, "state").expect("a state"),
                )
            }),
            declarations,
            text: record,
        };
        assert!(
            found.declarations.is_sorted_by(|left, right| {
                (left.path.as_bytes(), &left.seed)
                    < (right.path.as_bytes(), &right.seed)
            }),
            "by path, then by seed"
        );
        let seeds = found.seeds();
        assert_eq!(seeds.len(), found.declarations.len(), "no seed repeats");
        assert!(seeds.contains(found.entry.as_str()), "the entry is listed");
        found
    }

    fn seeds(&self) -> BTreeSet<&str> {
        self.declarations
            .iter()
            .map(|listed| listed.seed.as_str())
            .collect()
    }

    fn lists(&self, path: &str) -> bool {
        self.declarations.iter().any(|listed| listed.path == path)
    }

    /// The one entry at `path`.
    fn at(&self, path: &str) -> &Listed {
        let found = self
            .declarations
            .iter()
            .filter(|listed| listed.path == path)
            .collect::<Vec<_>>();
        let [listed] = found.as_slice() else {
            panic!("one `{path}`: {}", self.text);
        };
        listed
    }

    /// The paths under the target `@app`.
    fn own(&self) -> Vec<&str> {
        self.declarations
            .iter()
            .map(|listed| listed.path.as_str())
            .filter(|path| path.starts_with("@app."))
            .collect()
    }
}

fn built(
    target: &PreparedTarget,
    snapshot: &SourceSnapshot,
) -> (BuildIdentity, Evidence) {
    let (identity, evidence) = target.build_evidence(snapshot).expect("the evidence");
    assert_eq!(
        identity,
        build_identity(&inputs(snapshot, target)).expect("the identity"),
        "one preimage"
    );
    (identity, Evidence::read(evidence))
}

/// The build of the target `@app` of `tree`.
fn build(tree: &TempDir) -> (BuildIdentity, Evidence) {
    let snapshot = capture(tree.path()).expect("closed snapshot");
    built(&prepare(&snapshot), &snapshot)
}

fn fixture(project: &str, source: &str) -> (BuildIdentity, Evidence) {
    build(&TempDir::project("evidence", project, &[(MAIN, source)]))
}

/// The fixed module, its entry calling the function `name` before it ends.
fn calling(name: &str, argument: &str, rest: &str) -> String {
    let end = "    return finished(0u8)\n";
    assert_eq!(SOURCE.matches(end).count(), 1);
    let main = SOURCE.replace(
        end,
        &format!("    let _ be {name}({argument}) endlet\n{end}"),
    );
    format!("{main}\n{rest}")
}

/// A contract, its implementation for `I32`, and a call that rests on it
/// through a bound, which no name of the call spells.
const SHOWN: &str = "interface Display\n  fn render\n    takes {value: Self}\n    \
     returns text: Str\n  endfn\n  impl I32\n    fn render\n      takes {value: Self}\n      \
     returns text: Str\n      do\n        return \"i32\"\n    endfn\n  endimpl\n\
     endinterface\n\nfn show(T)\n  takes {x: T}\n  given {T: Display}\n  \
     returns text: Str\n  do\n    return Display.render(x)\nendfn\n\n\
     fn caller\n  returns text: Str\n  do\n    return show(1i32)\nendfn\n";

/// Two functions, each of which reaches the other.
const RECURSIVE: &str = "fn ping takes {n: I32} returns r: I32 do return pong(n) endfn\n\n\
     fn pong takes {n: I32} returns r: I32 do return ping(n) endfn\n";

/// The closure holds the entry, what it names in its module, and what those
/// name in the library, each with both identities. The binding of a grant
/// leaf states its recipe, and its policy when it has one.
#[test]
fn the_fixed_tree_states_its_closure_and_its_bindings() {
    let (_, evidence) = fixture(PROJECT, SOURCE);
    assert_eq!(evidence.entry, evidence.at("@app.main.main").seed);
    assert_eq!(
        evidence.own(),
        [
            "@app.main.finished",
            "@app.main.isCode",
            "@app.main.main",
            "@app.main.passed",
            "@app.main.readOnce",
        ]
    );
    for path in [
        "@std.env.EnvReadArgs",
        "@std.fs.DirReadText",
        "@std.fs.DirReadText.read",
        "@std.fs.RelativePath",
        "@std.process.ExitCode",
    ] {
        assert!(evidence.lists(path), "`{path}` is listed");
    }
    // A module is no entry, and neither is what the entry does not reach.
    for path in ["@app.main", "@std.env", "@std.fs", "@std.io.StdoutText"] {
        assert!(!evidence.lists(path), "`{path}` is not listed");
    }
    assert_eq!(evidence.approval, None);

    // The claim of a library declaration, written from chapter 05.
    let exit_code = evidence.at("@std.process.ExitCode");
    let seed = framed(
        "vibraDeclarationIdentityV2",
        None,
        &["std", "0.0.2", "@std.process", "", "@type", "ExitCode"],
    );
    assert_eq!(exit_code.seed, seed);
    let record = format!(
        "{{format: @claim.v2 declaration: \"{seed}\" kind: @type access: @public \
         representationAccess: @public signature: {{binders: [] typeInfo: @u8}} order: [] \
         defaults: [:] guards: [] implementations: [] targets: []}}"
    );
    assert_eq!(
        exit_code.claim.as_deref(),
        Some(hash(format!("vibraClaimIdentityV2\0{record}").as_bytes()).as_str())
    );

    // The project file writes both recipes and the policy in canonical form.
    let recipe = |start: &str, end: &str| {
        let from = PROJECT.find(start).expect("the recipe") + start.len();
        let length = PROJECT[from..].find(end).expect("its end");
        let text = &PROJECT[from..from + length];
        hash(format!("vibraRecipeIdentityV2\0{text}").as_bytes())
    };
    let from = PROJECT.find("{format: @scopePolicy.v1").expect("the policy");
    let length = PROJECT[from..].find(" after:").expect("its end");
    assert_eq!(
        evidence.bindings,
        [
            ("@args".to_owned(), recipe("@args: ", " @notes: "), None),
            (
                "@notes".to_owned(),
                recipe("@notes: ", "]}] dependencies:"),
                Some(hash(PROJECT[from..from + length].as_bytes())),
            ),
        ]
    );
}

/// Every identity is the one the whole snapshot gives, and the closure is
/// exactly what the witness records reach from the entry.
#[test]
fn identities_and_closure_are_those_of_the_whole_snapshot() {
    let source = calling("caller", "", &format!("{SHOWN}\n{RECURSIVE}"));
    let tree = TempDir::project("evidence-whole", PROJECT, &[(MAIN, &source)]);
    let (_, evidence) = build(&tree);

    let snapshot = capture(tree.path()).expect("closed snapshot");
    let input = resolve_input(&snapshot).expect("the library loads");
    let resolution = vibra_resolve::resolve(&input);
    let check = check_snapshot(&snapshot, None, &Expectations::default());
    let whole = identities(
        &snapshot,
        &input,
        &resolution,
        check.check(),
        check.entries(),
        check.covered(),
    )
    .expect("the identities");
    let mut local = 0;
    for listed in &evidence.declarations {
        assert_eq!(
            listed.witness.as_deref(),
            whole.witnesses.witness(&listed.seed),
            "{}",
            listed.path
        );
        if let Some(found) = whole.declarations.get(&listed.seed) {
            assert_eq!(listed.claim.as_deref(), found.claim(), "{}", listed.path);
            local += 1;
        }
    }
    assert!(local > 5, "the declarations of the tree: {local}");

    // The least fixed point over the member records, by rounds.
    let members = whole
        .witnesses
        .records()
        .iter()
        .flat_map(|record| record.members())
        .map(|member| (member.declaration.as_str(), member))
        .collect::<BTreeMap<_, _>>();
    let mut reached = BTreeSet::from([evidence.entry.as_str()]);
    loop {
        let next = reached
            .iter()
            .filter_map(|seed| members.get(seed))
            .flat_map(|member| {
                let uses = member.uses.iter().map(|used| used.declaration.as_str());
                let choices = member
                    .choices
                    .iter()
                    .map(|choice| choice.declaration.as_str());
                uses.chain(choices)
            })
            .chain(reached.iter().copied())
            .collect::<BTreeSet<_>>();
        if next == reached {
            break;
        }
        reached = next;
    }
    assert_eq!(evidence.seeds(), reached);
    for listed in &evidence.declarations {
        let member = members.get(listed.seed.as_str()).expect("a member");
        assert_eq!(listed.path, member.path);
    }
}

/// An `impl` block a choice names is listed at its own path, with a witness
/// and no claim. A change of it moves the caller's witness only.
#[test]
fn a_choice_lists_the_implementation_block() {
    const BLOCK: &str = "@app.main.Display.impl.\"I32\"";
    let source = calling("caller", "", SHOWN);
    let (_, before) = fixture(PROJECT, &source);
    let block = before.at(BLOCK);
    assert_eq!(block.claim, None);
    assert!(block.witness.is_some());
    assert!(!before.lists("@app.main"), "a module is no entry");
    for listed in &before.declarations {
        let block = listed.path.contains(".impl.") && listed.path.ends_with('"');
        assert_eq!(listed.claim.is_none(), block, "{}", listed.path);
    }
    // An implementation member the entry selects has a claim of its own.
    let equal = before.at("@std.builtin.U8.impl.\"Equatable\".equal");
    assert!(equal.claim.is_some() && equal.seed.ends_with(".equal"));

    let (_, after) = fixture(PROJECT, &source.replace("\"i32\"", "\"int\""));
    assert_eq!(before.seeds(), after.seeds());
    assert_ne!(block.witness, after.at(BLOCK).witness);
    let caller = "@app.main.caller";
    assert_ne!(before.at(caller).witness, after.at(caller).witness);
    assert_eq!(before.at(caller).claim, after.at(caller).claim);
}

/// A recursive group is reached whole and has one witness.
#[test]
fn a_recursive_group_is_listed_whole_under_one_witness() {
    let (_, evidence) = fixture(PROJECT, &calling("ping", "0i32", RECURSIVE));
    let ping = evidence.at("@app.main.ping");
    let pong = evidence.at("@app.main.pong");
    assert!(ping.witness.is_some());
    assert_eq!(ping.witness, pong.witness);
    assert_ne!(ping.claim, pong.claim);
    let sharing = evidence
        .declarations
        .iter()
        .filter(|listed| listed.witness == ping.witness)
        .count();
    assert_eq!(sharing, 2);
}

/// An edit to a declaration of the entry's module that the entry does not
/// reach, or to a module of another target, moves the revision and nothing
/// of the evidence.
#[test]
fn an_unselected_neighbour_moves_the_identity_and_not_the_evidence() {
    let unused = |value: u8| {
        format!("{SOURCE}\nfn unused returns value: U8 do return {value}u8 endfn\n")
    };
    let first = fixture(PROJECT, &unused(1));
    let second = fixture(PROJECT, &unused(2));
    assert!(!first.1.lists("@app.main.unused"));
    assert_ne!(first.0, second.0);
    assert_eq!(first.1, second.1);

    let project = PROJECT.replace(
        "] dependencies:",
        " {name: @helper kind: @lib root: \"src/helper\"}] dependencies:",
    );
    let helper = "src/helper/other.vib";
    let tree = TempDir::project(
        "evidence-neighbour",
        &project,
        &[
            (MAIN, SOURCE),
            (helper, "fn one returns n: U8 do return 1u8 endfn\n"),
        ],
    );
    let before = build(&tree);
    // Its body does not check, and the check of `@app` does not cover it.
    tree.write(helper, "fn one returns n: U8 do return \"text\" endfn\n");
    let after = build(&tree);
    assert_ne!(before.0, after.0);
    assert_eq!(before.1, after.1);
}

/// The closure follows a dependency's modules, and holds nothing of a
/// module no import reaches.
#[test]
fn the_closure_crosses_a_dependency() {
    const LIB: &str = r#"{format: @project.v2 package: {name: "pair" version: "0.1.0"} targets: [{name: @pair kind: @lib root: "src"}] dependencies: [:]}"#;
    const VALUE: &str =
        "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
    let project = PROJECT.replace(
        "dependencies: [:]",
        r#"dependencies: ["pair": {kind: @path path: "deps/pair"}]"#,
    );
    let main = format!(
        "use @pair.imported enduse\n{}",
        calling(
            "used",
            "",
            "fn used returns n: U8 do return imported.value() endfn\n"
        )
    );
    let tree = TempDir::project(
        "evidence-dependency",
        &project,
        &[
            (MAIN, &main),
            (
                "deps/pair/src/imported.vib",
                "use @pair.reached enduse\nfn value returns n: U8 visibility @public do return reached.value() endfn\n",
            ),
            ("deps/pair/src/reached.vib", VALUE),
            ("deps/pair/src/unimported.vib", VALUE),
            ("deps/pair/project.vibon", LIB),
        ],
    );
    let (_, evidence) = build(&tree);
    for path in ["@pair.imported.value", "@pair.reached.value"] {
        let listed = evidence.at(path);
        assert!(listed.claim.is_some() && listed.witness.is_some(), "{path}");
    }
    assert!(!evidence.lists("@pair.unimported.value"));
}

/// A symbol only startup performs is in `registry` and adds no entry.
#[test]
fn a_startup_operation_adds_no_declaration() {
    let (startup, read) = fixture(PROJECT, SOURCE);
    let (fixed, unread) = fixture(&PROJECT.replace(ARGUMENT, FIXED), SOURCE);
    assert!(startup.record.contains("\"env.readArgs\""));
    assert!(!fixed.record.contains("\"env.readArgs\""));
    assert!(!read.lists("@std.env.EnvReadArgs.read"));
    assert_eq!(read.seeds(), unread.seeds());
    // The recipe is part of the entry's claim and of nothing else listed.
    for (left, right) in read.declarations.iter().zip(&unread.declarations) {
        assert_eq!(left.witness, right.witness, "{}", left.path);
        assert_eq!(left.claim != right.claim, left.seed == read.entry);
    }
    assert_eq!(read.bindings[0], unread.bindings[0]);
    assert_ne!(read.bindings[1].1, unread.bindings[1].1);
    assert_eq!(read.bindings[1].2, unread.bindings[1].2);
}

/// The snapshot is compared before anything else of it is read: another one
/// is refused in either direction, whatever it changes.
#[test]
fn a_snapshot_the_target_was_not_prepared_from_is_refused() {
    let tree = TempDir::project("evidence-mixed", PROJECT, &[(MAIN, SOURCE)]);
    let first = capture(tree.path()).expect("closed snapshot");
    let edited = SOURCE.replace("a.txt", "b.txt");
    let second = first
        .with_module_bytes(MAIN, edited.as_bytes())
        .expect("the edited snapshot");
    let (one, two) = (prepare(&first), prepare(&second));
    let refused = "target was checked against a different snapshot";
    assert_eq!(one.build_evidence(&second), Err(refused));
    assert_eq!(two.build_evidence(&first), Err(refused));
    let empty = first.with_module_bytes(MAIN, b"").expect("a snapshot");
    assert_eq!(one.build_evidence(&empty), Err(refused));
    // Each of its own snapshot, however often, and after its tree is gone.
    drop(tree);
    let evidence = one.build_evidence(&first).expect("the evidence");
    assert_eq!(one.build_evidence(&first), Ok(evidence.clone()));
    assert_ne!(two.build_evidence(&second), Ok(evidence));
}

/// `approval` states the approval of this target alone, as the check of the
/// build decided it.
#[test]
fn the_approval_of_the_target_alone_is_stated() {
    let project = PROJECT.replace(
        "] dependencies:",
        " {name: @other kind: @bin root: \"src/other\" entry: @other.main.main effects: [] grants: [:]}] dependencies:",
    );
    let tree = TempDir::project(
        "evidence-approval",
        &project,
        &[
            (MAIN, SOURCE),
            (
                "src/other/main.vib",
                "use @std.process.ExitCode enduse\nproc main takes {} returns code: ExitCode performs {} do return ExitCode(0u8) endproc\n",
            ),
        ],
    );
    let approve = |target: &str, path: &str| {
        let snapshot = capture(tree.path()).expect("closed snapshot");
        let check = check_snapshot(&snapshot, None, &Expectations::default());
        let shown = present(&snapshot, &check, target).expect("a presentation");
        let approval = approval_document(&shown, &snapshot).expect("an approval");
        let bytes = approval.canonical_bytes();
        tree.write(path, &bytes);
        hash(bytes.as_bytes())
    };
    let (_, bare) = build(&tree);
    approve("@other", "approvals/other.vibon");
    let (_, other) = build(&tree);
    assert_eq!(other.approval, None);
    assert_eq!(other.text, bare.text);

    let identity = approve("@app", "approvals/app.vibon");
    let (_, current) = build(&tree);
    let stated = |state: ApprovalStatus| {
        Some((identity.clone(), state.as_atom().to_owned()))
    };
    assert_eq!(current.approval, stated(ApprovalStatus::Current));
    assert_eq!(
        current.text,
        format!(
            "{} approval: {{identity: \"{identity}\" state: @current}}}}",
            bare.text.strip_suffix('}').expect("a record")
        )
    );

    // A new pinned file voids the approval, and the build still states it.
    tree.write(
        "tests/support.vib",
        "fn value returns n: U8 visibility @public do return 0u8 endfn\n",
    );
    let (_, stale) = build(&tree);
    assert_eq!(stale.approval, stated(ApprovalStatus::Stale));
    assert_eq!(stale.declarations, current.declarations);
    assert_eq!(stale.bindings, current.bindings);
}
