//! Identities beside an error (M3 step 32c; `docs/spec/05-tooling.md`,
//! "Claim and witness"): an identity exists exactly when every field of its
//! record is decided. A field computed from an input the checker recovered
//! from is undecided, and an error no field is computed from removes
//! nothing. Every expected identity of a sound declaration is the one the
//! repaired tree gives it, computed here, never one read from the broken
//! tree.

use vibra_resolve::Resolution;
use vibra_workspace::approval::{ApprovalStatus, CauseKind};
use vibra_workspace::edit::plan::{AtomText, EditPlan, Operation, PostconditionKind};
use vibra_workspace::edit::{Planned, plan};
use vibra_workspace::identity::witness::WitnessError;
use vibra_workspace::identity::{Identities, IdentityError, identities};
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{Expand, MemberValue, QueryOptions, query};
use vibra_workspace::{
    Discovery, Expectations, WorkspaceCapture, check_snapshot, resolve_input,
};

use crate::support::{LIBRARY, TempDir};

/// The module every row keeps sound: a type with a member, a function, and a
/// caller of that function.
const KEEP: &str = "type Pair of {left: I32}\n  \
fn first takes {pair: Self} returns r: I32 do\n    return pair.left\n  endfn\n\
endtype\n\n\
fn keep returns r: I32 do\n  return 1i32\nendfn\n\n\
fn twice returns r: I32 do\n  return I32.add(keep() keep())\nendfn\n";

/// The declarations of [`KEEP`], by owner and name.
const KEPT: [(&str, &str); 4] =
    [("", "Pair"), ("Pair", "first"), ("", "keep"), ("", "twice")];

/// A function whose body has a type error.
const BAD: &str = "fn bad returns r: I32 do\n  return \"x\"\nendfn\n";

/// [`BAD`] repaired.
const GOOD: &str = "fn bad returns r: I32 do\n  return 1i32\nendfn\n";

/// One tree, captured, resolved, checked, and its identities.
struct Tree {
    _directory: TempDir,
    capture: WorkspaceCapture,
    resolution: Resolution,
    identities: Result<Identities, IdentityError>,
}

impl Tree {
    /// The library tree with `files` under `src/app`.
    fn of(label: &str, files: &[(&str, &str)]) -> Self {
        let files = files
            .iter()
            .map(|(path, text)| (format!("src/app/{path}"), *text))
            .collect::<Vec<_>>();
        let files = files
            .iter()
            .map(|(path, text)| (path.as_str(), *text))
            .collect::<Vec<_>>();
        Self::at(TempDir::project(label, LIBRARY, &files))
    }

    /// The tree in `directory`.
    fn at(directory: TempDir) -> Self {
        let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
        let snapshot = capture.snapshot().expect("a snapshot");
        let input = resolve_input(snapshot).expect("the library loads");
        let resolution = vibra_resolve::resolve(&input);
        let check = check_snapshot(snapshot, None, &Expectations::default());
        let identities = identities(
            snapshot,
            &input,
            &resolution,
            check.check(),
            check.entries(),
            check.covered(),
        );
        Self {
            _directory: directory,
            capture,
            resolution,
            identities,
        }
    }

    /// The identity of the declaration `name` owned by `owner` in `module`.
    fn declaration(&self, module: &str, owner: &str, name: &str) -> String {
        self.resolution
            .declarations()
            .iter()
            .find(|declaration| {
                let anchor = declaration.anchor();
                anchor.module() == module
                    && anchor.owner() == owner
                    && anchor.name() == name
            })
            .map(|declaration| declaration.identity().as_str().to_owned())
            .unwrap_or_else(|| panic!("no declaration {module} {owner} {name}"))
    }

    fn identities(&self) -> &Identities {
        self.identities.as_ref().expect("the identities")
    }

    /// The claim identity of `declaration`, or why it has none.
    fn claim(&self, declaration: &str) -> Result<String, String> {
        self.identities()
            .declarations
            .get(declaration)
            .map_or_else(|| Err("not listed".to_owned()), |found| found.claim.clone())
    }

    /// The witness identity of `declaration`, or why it has none.
    fn witness(&self, declaration: &str) -> Result<String, String> {
        self.identities().declarations.get(declaration).map_or_else(
            || Err("not listed".to_owned()),
            |found| found.witness.clone(),
        )
    }

    /// The claim and the witness of `name` owned by `owner` in `module`.
    fn both(
        &self,
        module: &str,
        owner: &str,
        name: &str,
    ) -> (Result<String, String>, Result<String, String>) {
        let declaration = self.declaration(module, owner, name);
        (self.claim(&declaration), self.witness(&declaration))
    }
}

/// Row 1: every declaration of [`KEEP`] in `broken` has the claim and the
/// witness it has in `repaired`.
fn keeps_both(broken: &Tree, repaired: &Tree) {
    for (owner, name) in KEPT {
        let expected = repaired.both("@app.keep", owner, name);
        assert!(
            expected.0.is_ok() && expected.1.is_ok(),
            "{name}: {expected:?}"
        );
        assert_eq!(
            broken.both("@app.keep", owner, name),
            expected,
            "{owner}.{name}"
        );
    }
}

/// Row 1: a type error in another declaration of the module.
#[test]
fn a_type_error_in_another_declaration_of_the_module_removes_nothing() {
    let broken = Tree::of("beside-module", &[("keep.vib", &format!("{KEEP}\n{BAD}"))]);
    let repaired = Tree::of("beside-module-repaired", &[("keep.vib", KEEP)]);
    keeps_both(&broken, &repaired);
}

/// Row 1: a type error in another module.
#[test]
fn a_type_error_in_another_module_removes_nothing() {
    let broken = Tree::of("beside-type", &[("keep.vib", KEEP), ("other.vib", BAD)]);
    let repaired = Tree::of("beside-type-repaired", &[("keep.vib", KEEP)]);
    keeps_both(&broken, &repaired);
}

/// Row 1: an unresolved name in another module.
#[test]
fn an_unresolved_name_in_another_module_removes_nothing() {
    let unresolved = "fn bad returns r: I32 do\n  return missing()\nendfn\n";
    let broken = Tree::of(
        "beside-name",
        &[("keep.vib", KEEP), ("other.vib", unresolved)],
    );
    let repaired = Tree::of("beside-name-repaired", &[("keep.vib", KEEP)]);
    keeps_both(&broken, &repaired);
}

/// Row 1: a redeclaration in another module.
#[test]
fn a_redeclaration_in_another_module_removes_nothing() {
    let twice = format!("{GOOD}\n{GOOD}");
    let broken = Tree::of("beside-twice", &[("keep.vib", KEEP), ("other.vib", &twice)]);
    let repaired = Tree::of("beside-twice-repaired", &[("keep.vib", KEEP)]);
    keeps_both(&broken, &repaired);
}

/// Row 2: a type error in a body leaves the claim, which is the repaired
/// declaration's, and removes the witness.
#[test]
fn a_type_error_in_a_body_keeps_the_claim_and_removes_the_witness() {
    let broken = Tree::of("body-error", &[("other.vib", BAD)]);
    let repaired = Tree::of("body-error-repaired", &[("other.vib", GOOD)]);
    let (claim, witness) = broken.both("@app.other", "", "bad");
    let (expected, _) = repaired.both("@app.other", "", "bad");
    assert!(expected.is_ok(), "{expected:?}");
    assert_eq!(claim, expected);
    assert!(witness.is_err(), "{witness:?}");
}

/// Row 2: an unknown type in a parameter leaves the `signature` field
/// undecided, so there is no claim, and the reason names that field.
#[test]
fn an_unknown_parameter_type_removes_the_claim_naming_the_field() {
    let unknown = "fn bad takes {n: Missing} returns r: I32 do\n  return 1i32\nendfn\n";
    let broken = Tree::of(
        "header-error",
        &[("keep.vib", KEEP), ("other.vib", unknown)],
    );
    let (claim, witness) = broken.both("@app.other", "", "bad");
    let reason = claim.expect_err("no claim");
    assert!(reason.contains("`signature`"), "{reason}");
    assert!(witness.is_err(), "{witness:?}");
}

/// Row 3: the caller of a broken declaration, and its caller, keep their
/// claims, the repaired tree's, and have no witness; each reason names the
/// dependency that has none.
#[test]
fn the_callers_of_a_broken_declaration_keep_their_claims_and_no_witness() {
    let callers = "fn caller returns r: I32 do\n  return bad()\nendfn\n\n\
                   fn top returns r: I32 do\n  return caller()\nendfn\n";
    let broken = Tree::of("callers", &[("other.vib", &format!("{BAD}\n{callers}"))]);
    let repaired = Tree::of(
        "callers-repaired",
        &[("other.vib", &format!("{GOOD}\n{callers}"))],
    );
    for (name, dependency) in [("caller", "bad"), ("top", "caller")] {
        let (claim, witness) = broken.both("@app.other", "", name);
        let (expected, _) = repaired.both("@app.other", "", name);
        assert!(expected.is_ok(), "{expected:?}");
        assert_eq!(claim, expected, "{name}");
        let reason = witness.expect_err("no witness");
        let named = broken.declaration("@app.other", "", dependency);
        assert!(reason.contains(&named), "{name}: {reason}");
    }
}

/// Row 4: a workspace with a module that has no canonical text has no
/// witness, and no identity of any declaration is computed, as before.
#[test]
fn a_module_with_no_canonical_text_leaves_no_witness_anywhere() {
    let unreadable = "fn bad returns r: I32 do\n  return\nendfn\n";
    let tree = Tree::of(
        "no-canonical",
        &[("keep.vib", KEEP), ("other.vib", unreadable)],
    );
    assert!(
        matches!(
            tree.identities,
            Err(IdentityError::Witness(WitnessError::NoCanonicalForm { .. }))
        ),
        "{:?}",
        tree.identities
    );
}

/// The interfaces of row 5.
const LOG: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\n\
                   endinterface\n\n";

/// The `ceiling` and `effects` of the `facts` record of `identity` in the
/// `declarations` expansion of `capture`.
fn rows(capture: &WorkspaceCapture, identity: &str) -> (Json, Json) {
    let options = QueryOptions {
        include: Vec::new(),
        expand: vec![Expand::Declarations],
    };
    let result = query(capture, "@workspace", &options).expect("an answer");
    let Some((_, member)) = result.expansions.into_iter().next() else {
        panic!("no expansion");
    };
    let Some(MemberValue::Semantic(Json::Array(records))) = member.value else {
        panic!("no list");
    };
    let field = |json: &Json, name: &str| match json {
        Json::Object(fields) => fields
            .iter()
            .find_map(|(key, value)| (key == name).then(|| value.clone()))
            .unwrap_or(Json::Null),
        _ => Json::Null,
    };
    let record = records
        .iter()
        .find(|record| field(record, "id") == Json::String(identity.to_owned()))
        .unwrap_or_else(|| panic!("no record of {identity}"));
    let facts = field(record, "facts");
    (field(&facts, "ceiling"), field(&facts, "effects"))
}

/// Row 5: a repeat in a row is a spelling. The claim is the claim without
/// the repeat, the `ceiling` and `effects` facts are exact and the repaired
/// row's, and the witness, of the text as written, differs from the
/// repaired one.
#[test]
fn a_repeat_in_a_row_leaves_every_fact_decided() {
    let written = |row: &str| {
        format!(
            "{LOG}proc p returns d: Void performs {row} do\n  return void\nendproc\n"
        )
    };
    let broken = Tree::of("repeat", &[("keep.vib", &written("{Log Log}"))]);
    let repaired = Tree::of("repeat-repaired", &[("keep.vib", &written("{Log}"))]);
    let (claim, witness) = broken.both("@app.keep", "", "p");
    let (expected, repaired_witness) = repaired.both("@app.keep", "", "p");
    assert!(expected.is_ok(), "{expected:?}");
    assert_eq!(claim, expected);
    let witness = witness.expect("a witness");
    assert_ne!(Ok(witness), repaired_witness);
    let identity = broken.declaration("@app.keep", "", "p");
    let found = rows(&broken.capture, &identity);
    let expected = rows(&repaired.capture, &identity);
    assert_ne!(expected.0, Json::Null);
    assert_ne!(expected.1, Json::Null);
    assert_eq!(found, expected);
}

/// The tree of the corpus case `V2-GRANT-approval-current`, copied.
fn approved(label: &str) -> TempDir {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/GRANT/V2-GRANT-approval-current/tree");
    let directory = TempDir::new(label);
    let mut pending = vec![std::path::PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in std::fs::read_dir(from.join(&relative)).expect("a directory") {
            let entry = entry.expect("an entry");
            let name = relative.join(entry.file_name());
            if entry.file_type().expect("a type").is_dir() {
                pending.push(name);
            } else {
                let text = std::fs::read_to_string(entry.path()).expect("a file");
                directory.write(&name.to_string_lossy().replace('\\', "/"), &text);
            }
        }
    }
    directory
}

/// The state and causes of the one approval of the tree in `directory`.
fn approval(directory: &TempDir) -> (ApprovalStatus, Vec<CauseKind>) {
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(check.has_errors(), "{:?}", check.diagnostics());
    let [state] = check.approvals() else {
        panic!("{:?}", check.approvals());
    };
    (
        state.state,
        state.causes.iter().map(|cause| cause.kind).collect(),
    )
}

/// Row 6: an error in a module the approval does not pin, and not in the
/// entry's signature, leaves the approval `@current`.
#[test]
fn an_error_beside_the_entry_leaves_the_approval_current() {
    let directory = approved("approval-beside");
    directory.write("src/gate/extra.vib", BAD);
    assert_eq!(approval(&directory), (ApprovalStatus::Current, Vec::new()));
}

/// Row 6: an error in the entry's signature leaves its claim undecided
/// under a check that ran, so the approval is `@stale` with one `@claim`
/// cause.
#[test]
fn an_error_in_the_entry_signature_makes_the_approval_stale() {
    let directory = approved("approval-signature");
    let main =
        std::fs::read_to_string(directory.join("src/gate/main.vib")).expect("main");
    let broken = main.replacen("    out: StdoutText\n", "    out: Missing\n", 1);
    assert_ne!(broken, main);
    directory.write("src/gate/main.vib", &broken);
    assert_eq!(
        approval(&directory),
        (ApprovalStatus::Stale, vec![CauseKind::Claim])
    );
}

/// Row 7: an `edit replace` of a body that repairs a type error states no
/// `@claim` for the declaration, one `@witness` from `@unavailable` for it
/// and for each declaration that reaches it, and nothing for the others.
#[test]
fn repairing_a_body_states_the_witnesses_that_reach_it() {
    let callers = "fn caller returns r: I32 do\n  return bad()\nendfn\n\n\
                   fn top returns r: I32 do\n  return caller()\nendfn\n";
    let tree = Tree::of(
        "repair",
        &[
            ("keep.vib", KEEP),
            ("other.vib", &format!("{BAD}\n{callers}")),
        ],
    );
    let directory = TempDir::project(
        "repair-plan",
        LIBRARY,
        &[
            ("src/app/keep.vib", KEEP),
            ("src/app/other.vib", &format!("{BAD}\n{callers}")),
        ],
    );
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    let operation = Operation::Replace {
        subject: AtomText::parse("@app.other.bad.do").expect("an atom"),
        text: "return 1i32".to_owned(),
    };
    let plan: EditPlan = match plan(&capture, &[operation]).expect("an answer") {
        Planned::Plan(proposal) => proposal.plan,
        other => panic!("not a plan: {other:?}"),
    };
    let reached =
        ["bad", "caller", "top"].map(|name| tree.declaration("@app.other", "", name));
    let stated = plan
        .postconditions
        .iter()
        .filter(|postcondition| {
            matches!(
                postcondition.kind,
                PostconditionKind::Claim | PostconditionKind::Witness
            )
        })
        .map(|postcondition| {
            (
                postcondition.declaration.clone(),
                format!("{:?}", postcondition.kind),
                postcondition.before.clone(),
            )
        })
        .collect::<Vec<_>>();
    let mut expected = reached
        .iter()
        .map(|identity| {
            (
                identity.clone(),
                format!("{:?}", PostconditionKind::Witness),
                Some("@unavailable".to_owned()),
            )
        })
        .collect::<Vec<_>>();
    expected.sort();
    let mut stated = stated;
    stated.sort();
    assert_eq!(stated, expected, "{:?}", plan.postconditions);
}

/// The test module of the missing-import row, after its imports.
const STARTS: &str = "use @std.test.TestWorld enduse\n\n\
                      test \"starts\" takes {w: TestWorld} performs {TestWorld} do endtest\n";

/// Row 5, the missing required import: `@module.missingRequiredImport` is a
/// decided diagnostic, as the repeat is. The test keeps the claim and the
/// witness it has with the import: its claim is computed from its header
/// alone, and its witness record holds the test's own text, the uses of
/// that text, the choices made in it, and its dependencies, none of which
/// the module's import list is part of.
#[test]
fn a_missing_required_import_leaves_the_tests_identities() {
    let tree = |label: &str, tests: &str| {
        Tree::at(TempDir::project(
            label,
            LIBRARY,
            &[("src/app/keep.vib", KEEP), ("tests/smoke.vib", tests)],
        ))
    };
    let broken = tree("missing-import", STARTS);
    let repaired = tree(
        "missing-import-repaired",
        &format!("use @std.assert enduse\n\n{STARTS}"),
    );
    let expected = repaired.both("@tests.smoke", "", "starts");
    assert!(expected.0.is_ok() && expected.1.is_ok(), "{expected:?}");
    assert_eq!(broken.both("@tests.smoke", "", "starts"), expected);
    keeps_both(&broken, &repaired);
}

/// The module of the body row: `pick`'s contract call on `T`, whose bound
/// leaves `Item` open, is a form this checker does not support, after the
/// corpus case `V2-PROJECT-test-unavailable-closure`.
pub(crate) const HOLDER: &str = "interface Holder(T)\n  given {T: Iter}\n  \
fn pick\n    takes {holder: Self source: T}\n    returns found: I32\n    do\n      \
BODY\n      return 1i32\n  endfn\nendinterface\n\n\
type Box of I32\n  visibility @public\n  impl Holder(List(I32))\n  endimpl\nendtype\n\n\
fn viaHolder\n  takes {}\n  returns found: I32\n  visibility @public\n  do\n    \
return Holder.pick(Box(1i32) [1i32])\nendfn\n";

/// Row 8, a body the checker does not record as written: the choice of
/// `Item` is a placeholder, not the type the text gives. `pick` keeps the
/// claim it has without the call and has no witness; its caller keeps its
/// claim and loses only its witness.
#[test]
fn an_unsupported_form_in_a_body_keeps_the_claim_and_removes_the_witness() {
    let broken = Tree::of(
        "unsupported-body",
        &[
            ("keep.vib", KEEP),
            (
                "holder.vib",
                &HOLDER.replace("BODY", "let _ be Iter.next(source) endlet"),
            ),
        ],
    );
    let repaired = Tree::of(
        "unsupported-body-repaired",
        &[
            ("keep.vib", KEEP),
            (
                "holder.vib",
                &HOLDER.replace("BODY", "let _ be 1i32 endlet"),
            ),
        ],
    );
    for name in [("Holder", "pick"), ("", "viaHolder")] {
        let (claim, witness) = broken.both("@app.holder", name.0, name.1);
        let (expected, _) = repaired.both("@app.holder", name.0, name.1);
        assert!(expected.is_ok(), "{name:?}: {expected:?}");
        assert_eq!(claim, expected, "{name:?}");
        assert!(witness.is_err(), "{name:?}: {witness:?}");
    }
    keeps_both(&broken, &repaired);
}

/// Row 8, a site the checker records as written: the fold of a guard with
/// `else` reaches the reduction limit, after the corpus case
/// `V2-CONTRACT-guard-else-limit`. The guard is checked as written and only
/// its fold is not decided, so `@tool.limitExceeded` removes nothing:
/// `guarded` and its caller keep both identities.
#[test]
fn a_limit_reached_on_a_guard_checked_as_written_keeps_both() {
    let mut chain = String::from(
        "fn guarded takes {x: I32} returns r: I32 requires f30(1i32) else 0i32 do return x endfn\n\
         fn f0 takes {x: I32} returns r: Bool do return Ordered.greater(x 0i32) endfn\n",
    );
    for at in 1..=30 {
        let below = at - 1;
        chain.push_str(&format!(
            "fn f{at} takes {{x: I32}} returns r: Bool do return Bool.and(f{below}(x) f{below}(x)) endfn\n"
        ));
    }
    chain.push_str("fn main returns r: I32 do return guarded(1i32) endfn\n");
    let tree = Tree::of("limit-reached", &[("main.vib", &chain)]);
    for name in ["guarded", "main"] {
        let (claim, witness) = tree.both("@app.main", "", name);
        assert!(
            claim.is_ok() && witness.is_ok(),
            "{name}: {claim:?} {witness:?}"
        );
    }
}

/// A module beside the body row's with an obligation: the bare `requires`
/// of `positive` at its call in `usePositive`.
const GUARD: &str = "fn positive takes {n: I32} returns r: I32 requires Ordered.greater(n 0i32) do\n  \
return n\nendfn\n\nfn usePositive returns r: I32 do\n  return positive(1i32)\nendfn\n";

/// Row 8, what `check` states beside an unsupported form: the one
/// `@tool.unavailable`, the obligation of `usePositive` at the site and with
/// the status it has with the form repaired, and the `@types.v2` records of
/// the repaired tree. Only what rests on the form is lost: the facts of
/// `pick`'s body, which state no obligation and no record. The proof's
/// rules differ: with the form repaired the program assembles and the guard
/// is decided by evaluation, beside it by the integer facts.
#[test]
fn check_beside_an_unsupported_form_states_what_does_not_rest_on_it() {
    let tree = |label: &str, body: &str| {
        let directory = TempDir::project(
            label,
            LIBRARY,
            &[
                ("src/app/guard.vib", GUARD),
                ("src/app/holder.vib", &HOLDER.replace("BODY", body)),
            ],
        );
        let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
        let snapshot = capture.snapshot().expect("a snapshot");
        let check = check_snapshot(snapshot, None, &Expectations::default());
        let result = check.check().expect("a check");
        let codes = check
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.code().as_atom().to_owned())
            .collect::<Vec<_>>();
        let obligations = result
            .obligations()
            .iter()
            .map(|obligation| {
                (
                    obligation.declaration().to_owned(),
                    obligation.source_id().to_owned(),
                    obligation.span(),
                    obligation.status(),
                )
            })
            .collect::<Vec<_>>();
        // The records, without the obligations, which the line above reads.
        let records = result.types_document().map(|document| {
            document
                .split(" obligations: [")
                .next()
                .unwrap_or_default()
                .to_owned()
        });
        (codes, obligations, records)
    };
    let (codes, obligations, types) =
        tree("check-unsupported", "let _ be Iter.next(source) endlet");
    let (clean, expected, document) =
        tree("check-unsupported-repaired", "let _ be 1i32 endlet");
    assert_eq!(codes, ["@tool.unavailable"]);
    assert!(clean.is_empty(), "{clean:?}");
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(obligations, expected);
    assert!(document.is_some());
    assert_eq!(types, document);
}
