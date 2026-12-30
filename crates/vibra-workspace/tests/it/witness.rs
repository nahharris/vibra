//! Step 13: the witness of every declaration (`docs/spec/05-tooling.md`,
//! "Snapshot, claim and witness identity"; Q4, Q5, Q6, Q46, Q57).
//!
//! [`corpus_witnesses`] reads the `V2-TOOL-witness-*` trees of the corpus:
//! each case's `tree/` is the accepted program the runner checks, and its
//! `variant/` (and `layout/`) the program the row compares it with. The
//! `ATK-` rows are the other tests of this file.

use std::path::{Path, PathBuf};

use vibra_resolve::{Resolution, ResolveInput};
use vibra_syntax::{TokenKind, lex};
use vibra_types::{CheckedEdge, EdgeKind};
use vibra_workspace::identity::witness::{
    Member, WitnessError, WitnessRecord, Witnesses, groups, witnesses,
};
use vibra_workspace::{COMMAND_STACK, Expectations, check_snapshot, resolve_input};

use crate::support::{TempDir, capture};

/// The project of the trees this file writes.
const PROJECT: &str = "{format = @project.v2 package = {name = \"app\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}";

/// What the witnesses of one tree rest on.
struct Inputs {
    input: ResolveInput,
    resolution: Resolution,
    edges: Vec<CheckedEdge>,
    errors: bool,
}

/// The resolution and the checked edges of the project at `root`.
fn inputs(root: &Path) -> Inputs {
    let snapshot = capture(root).expect("the tree is captured");
    let input = resolve_input(&snapshot).expect("the library loads");
    let resolution = vibra_resolve::resolve(&input);
    let check = check_snapshot(&snapshot, None, &Expectations::default());
    let edges = check
        .check()
        .map(|result| result.checked_edges().to_vec())
        .unwrap_or_default();
    Inputs {
        input,
        resolution,
        edges,
        errors: check.has_errors(),
    }
}

/// The witnesses of the project at `root`.
fn witnesses_at(root: &Path) -> Witnesses {
    let inputs = inputs(root);
    witnesses(&inputs.input, &inputs.resolution, &inputs.edges)
        .expect("the tree has witnesses")
}

/// The directory of the corpus case `id`.
fn case(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/TOOL")
        .join(id)
}

/// The witnesses of the tree `tree` of the corpus case `id`, which checks
/// clean.
fn corpus(id: &str, tree: &str) -> Witnesses {
    let found = inputs(&case(id).join(tree));
    assert!(!found.errors, "{id}/{tree} checks clean");
    witnesses(&found.input, &found.resolution, &found.edges)
        .expect("the tree has witnesses")
}

/// The witnesses of the tree `tree` of the corpus case `id`, which does not
/// resolve.
fn corpus_unresolved(id: &str, tree: &str) -> Witnesses {
    let found = inputs(&case(id).join(tree));
    assert!(found.errors, "{id}/{tree} does not resolve");
    // The check goes on past the resolution failure: every edge it records
    // in a module of the tree is made by a declaration the resolution holds.
    for edge in found
        .edges
        .iter()
        .filter(|edge| !edge.site.source_id.starts_with('@'))
    {
        assert!(
            found
                .resolution
                .declarations()
                .iter()
                .any(|declaration| declaration.identity().as_str() == edge.from),
            "{edge:?}"
        );
    }
    witnesses(&found.input, &found.resolution, &found.edges)
        .expect("the tree has witnesses")
}

/// The member at `path`.
fn member<'w>(witnesses: &'w Witnesses, path: &str) -> &'w Member {
    witnesses
        .records()
        .iter()
        .flat_map(WitnessRecord::members)
        .find(|member| member.path == path)
        .unwrap_or_else(|| panic!("no member {path}"))
}

/// The identity of the member at `path`.
fn identity(witnesses: &Witnesses, path: &str) -> String {
    member(witnesses, path).declaration.clone()
}

/// The witness of the member at `path`.
fn witness(witnesses: &Witnesses, path: &str) -> String {
    witnesses
        .witness(&identity(witnesses, path))
        .expect("a witness")
        .to_owned()
}

/// The record of the group of the member at `path`.
fn record<'w>(witnesses: &'w Witnesses, path: &str) -> &'w WitnessRecord {
    witnesses
        .record(&identity(witnesses, path))
        .expect("a record")
}

/// The identities the record of `path` depends on.
fn dependencies(witnesses: &Witnesses, path: &str) -> Vec<String> {
    record(witnesses, path)
        .dependencies()
        .iter()
        .map(|dependency| dependency.declaration.clone())
        .collect()
}

/// The tokens of a canonical text, read again: whitespace and comments
/// dropped.
fn tokens(text: &str) -> Vec<&str> {
    lex(text)
        .tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Whitespace)
        .filter_map(|token| token.span.text(text))
        .filter(|token| !token.starts_with("//"))
        .collect()
}

/// The ordinal of the `nth` token spelled `spelling` in `text`.
fn ordinal(text: &str, spelling: &str, nth: usize) -> u64 {
    let at = tokens(text)
        .iter()
        .enumerate()
        .filter(|(_, token)| **token == spelling)
        .nth(nth)
        .map(|(at, _)| at)
        .unwrap_or_else(|| panic!("no token {spelling} in {text}"));
    u64::try_from(at).expect("an ordinal")
}

/// A project of `files` under the library project of this file.
fn project(label: &str, files: &[(&str, &str)]) -> TempDir {
    TempDir::project(label, PROJECT, files)
}

/// The rows of the matrix that the corpus holds, one test each.
mod corpus_witnesses {
    use super::*;

    #[test]
    fn alias_swap_differs() {
        let id = "V2-TOOL-witness-alias-swap-differs";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let f = "@app.main.f";
        let (a, b) = (
            identity(&before, "@app.lib.a"),
            identity(&before, "@app.lib.b"),
        );
        assert_eq!(member(&before, f).body, member(&after, f).body);
        assert_eq!(dependencies(&before, f), dependencies(&after, f));
        assert_ne!(witness(&before, f), witness(&after, f));
        let x = ordinal(&member(&before, f).body, "x", 0);
        let bound = |witnesses: &Witnesses| {
            member(witnesses, f)
                .uses
                .iter()
                .find(|used| used.token == x)
                .map(|used| used.declaration.clone())
        };
        assert_eq!(bound(&before), Some(a));
        assert_eq!(bound(&after), Some(b));
    }

    #[test]
    fn selection_changes_caller() {
        let id = "V2-TOOL-witness-selection-changes-caller";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let show = "@app.show.show";
        let chosen = |witnesses: &Witnesses| {
            member(witnesses, show)
                .choices
                .iter()
                .filter(|choice| choice.kind == EdgeKind::ImplementationMember)
                .map(|choice| choice.declaration.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            chosen(&before),
            [identity(&before, "@app.model.Pair.impl.\"Display\".render")]
        );
        assert_eq!(
            chosen(&after),
            [identity(
                &after,
                "@app.display.Display.impl.\"Pair\".render"
            )]
        );
        assert_ne!(witness(&before, show), witness(&after, show));
        let source = |tree: &str| {
            std::fs::read(case(id).join(tree).join("src/app/show.vib")).expect("show")
        };
        assert_eq!(source("tree"), source("variant"));
    }

    #[test]
    fn two_sites_one_declaration() {
        let id = "V2-TOOL-witness-two-sites-one-declaration";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let main = "@app.main.main";
        let defaults = |witnesses: &Witnesses| {
            member(witnesses, main)
                .choices
                .iter()
                .filter(|choice| choice.kind == EdgeKind::DefaultMember)
                .cloned()
                .collect::<Vec<_>>()
        };
        let sites = defaults(&before);
        assert_eq!(sites.len(), 3, "{sites:#?}");
        let mut ordinals = sites.iter().map(|choice| choice.site).collect::<Vec<_>>();
        ordinals.dedup();
        assert_eq!(ordinals.len(), 3);
        let mut instantiations = sites
            .iter()
            .map(|choice| choice.instantiation.clone())
            .collect::<Vec<_>>();
        instantiations.sort();
        instantiations.dedup();
        assert_eq!(instantiations.len(), 2);
        assert!(
            sites
                .iter()
                .all(|choice| choice.declaration == sites[0].declaration)
        );
        let exchanged = defaults(&after);
        assert_ne!(witness(&before, main), witness(&after, main));
        let chosen = |choices: &[vibra_workspace::identity::witness::Choice]| {
            let mut chosen = choices
                .iter()
                .map(|choice| choice.declaration.clone())
                .collect::<Vec<_>>();
            chosen.sort();
            chosen.dedup();
            chosen
        };
        assert_eq!(chosen(&sites), chosen(&exchanged));
        assert_eq!(sites[0].instantiation, exchanged[2].instantiation);
        assert_eq!(sites[2].instantiation, exchanged[0].instantiation);
    }

    #[test]
    fn impl_target_comment_same() {
        let id = "V2-TOOL-witness-impl-target-comment-same";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let show = "@app.main.show";
        let expected = vibra_resolve::implementation_identity(
            "app",
            "0.1.0",
            "@app.main",
            "Box",
            "Feed(U8)",
        );
        let member_choice = |witnesses: &Witnesses| {
            member(witnesses, show)
                .choices
                .iter()
                .find(|choice| choice.kind == EdgeKind::ImplementationMember)
                .map(|choice| choice.declaration.clone())
        };
        assert_eq!(
            member_choice(&before),
            Some(expected.member("feed").to_string())
        );
        assert_eq!(member(&before, show).choices, member(&after, show).choices);
        assert_eq!(witness(&before, show), witness(&after, show));
    }

    #[test]
    fn impl_target_atom_respelled_same() {
        let id = "V2-TOOL-witness-impl-target-atom-respelled-same";
        let written =
            std::fs::read(case(id).join("tree/src/app/main.vib")).expect("tree");
        let formatted =
            std::fs::read_to_string(case(id).join("variant/src/app/main.vib"))
                .expect("variant");
        let document = vibra_syntax::parse_source(None, &written);
        assert_eq!(
            vibra_fmt::format_document(&document).as_deref(),
            Some(formatted.as_str()),
            "variant/ is tree/ after fmt"
        );
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let show = "@app.main.show";
        let block = "@app.main.Box.impl.\"Feed(@\\\"A\\\")\"";
        assert_eq!(member(&before, show).choices, member(&after, show).choices);
        assert!(!member(&before, show).choices.is_empty());
        assert_eq!(witness(&before, show), witness(&after, show));
        assert_eq!(witness(&before, block), witness(&after, block));
    }

    #[test]
    fn import_newly_resolves() {
        let id = "V2-TOOL-witness-import-newly-resolves";
        let (before, after) = (corpus_unresolved(id, "variant"), corpus(id, "tree"));
        let f = "@app.main.f";
        let helper = identity(&after, "@app.lib.helper");
        let call = ordinal(&member(&after, f).body, "helper", 0);
        let names = |witnesses: &Witnesses| {
            member(witnesses, f)
                .uses
                .iter()
                .any(|used| used.declaration == helper)
        };
        assert!(!names(&before));
        assert!(
            member(&after, f)
                .uses
                .iter()
                .any(|used| used.declaration == helper && used.token == call)
        );
        assert_ne!(witness(&before, f), witness(&after, f));
    }

    #[test]
    fn import_stops_resolving() {
        let id = "V2-TOOL-witness-import-stops-resolving";
        let (before, after) = (corpus(id, "tree"), corpus_unresolved(id, "variant"));
        let f = "@app.main.f";
        let helper = identity(&before, "@app.lib.helper");
        let names = |witnesses: &Witnesses| {
            member(witnesses, f)
                .uses
                .iter()
                .filter(|used| used.declaration == helper)
                .count()
        };
        assert_eq!(names(&before), 1);
        assert_eq!(names(&after), 0);
        assert_eq!(
            member(&before, f).uses.len(),
            member(&after, f).uses.len() + 1
        );
        assert_ne!(witness(&before, f), witness(&after, f));
    }

    #[test]
    fn dependency_change() {
        let id = "V2-TOOL-witness-dependency-change";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        for path in ["@app.main.g", "@app.main.f"] {
            assert_ne!(witness(&before, path), witness(&after, path), "{path}");
        }
        let g = identity(&before, "@app.main.g");
        let pinned = record(&before, "@app.main.f")
            .dependencies()
            .iter()
            .find(|dependency| dependency.declaration == g)
            .map(|dependency| dependency.witness.clone());
        assert_eq!(pinned, Some(witness(&before, "@app.main.g")));
    }

    #[test]
    fn transitive() {
        let id = "V2-TOOL-witness-transitive";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        for path in ["@app.main.h", "@app.main.g", "@app.main.f"] {
            assert_ne!(witness(&before, path), witness(&after, path), "{path}");
        }
    }

    #[test]
    fn unrelated_same() {
        let id = "V2-TOOL-witness-unrelated-same";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_eq!(
            witness(&before, "@app.main.f"),
            witness(&after, "@app.main.f")
        );
        assert_ne!(
            witness(&before, "@app.main.k"),
            witness(&after, "@app.main.k")
        );
    }

    #[test]
    fn group_acyclic() {
        let witnesses = corpus("V2-TOOL-witness-group-acyclic", "tree");
        let (even, odd) = (
            identity(&witnesses, "@app.main.even"),
            identity(&witnesses, "@app.main.odd"),
        );
        assert_eq!(witnesses.group(&even), witnesses.group(&odd));
        assert_eq!(
            witness(&witnesses, "@app.main.even"),
            witness(&witnesses, "@app.main.odd")
        );
        let group = record(&witnesses, "@app.main.even");
        let paths = group
            .members()
            .iter()
            .map(|member| member.path.as_str())
            .collect::<Vec<_>>();
        assert_eq!(paths, ["@app.main.even", "@app.main.odd"]);
        let named = dependencies(&witnesses, "@app.main.even");
        assert!(!named.contains(&even) && !named.contains(&odd), "{named:?}");
    }

    #[test]
    fn member_edit_changes_owner() {
        let id = "V2-TOOL-witness-member-edit-changes-owner";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        for path in ["@app.main.Box.twice", "@app.main.Box"] {
            assert_ne!(witness(&before, path), witness(&after, path), "{path}");
        }
        assert!(
            member(&before, "@app.main.Box")
                .body
                .contains(&member(&before, "@app.main.Box.twice").body)
        );
    }

    #[test]
    fn member_own_group() {
        let witnesses = corpus("V2-TOOL-witness-member-own-group", "tree");
        let twice = record(&witnesses, "@app.main.Box.twice");
        let paths = twice
            .members()
            .iter()
            .map(|member| member.path.as_str())
            .collect::<Vec<_>>();
        assert_eq!(paths, ["@app.main.Box.twice"]);
        assert_ne!(
            witness(&witnesses, "@app.main.Box.twice"),
            witness(&witnesses, "@app.main.Box")
        );
    }

    #[test]
    fn std_reference() {
        let witnesses = corpus("V2-TOOL-witness-std-reference", "tree");
        let length = identity(&witnesses, "@std.str.Str.length");
        let pinned = record(&witnesses, "@app.main.f")
            .dependencies()
            .iter()
            .find(|dependency| dependency.declaration == length)
            .map(|dependency| dependency.witness.clone());
        assert_eq!(pinned, Some(witness(&witnesses, "@std.str.Str.length")));
    }

    #[test]
    fn dependency_package() {
        let id = "V2-TOOL-witness-dependency-package";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let cents = identity(&before, "@money.amount.cents");
        assert!(dependencies(&before, "@app.main.price").contains(&cents));
        assert_ne!(
            witness(&before, "@money.amount.cents"),
            witness(&after, "@money.amount.cents")
        );
        assert_ne!(
            witness(&before, "@app.main.price"),
            witness(&after, "@app.main.price")
        );
    }

    #[test]
    fn signature_reference() {
        let id = "V2-TOOL-witness-signature-reference";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let user = identity(&before, "@app.main.User");
        assert!(dependencies(&before, "@app.main.f").contains(&user));
        assert_eq!(
            member(&before, "@app.main.f").body,
            member(&after, "@app.main.f").body
        );
        assert_ne!(
            witness(&before, "@app.main.f"),
            witness(&after, "@app.main.f")
        );
    }

    #[test]
    fn selected_body_changes_caller() {
        let id = "V2-TOOL-witness-selected-body-changes-caller";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let render = identity(&before, "@app.main.Display.impl.\"I32\".render");
        assert!(dependencies(&before, "@app.main.show").contains(&render));
        assert_eq!(
            member(&before, "@app.main.show").body,
            member(&after, "@app.main.show").body
        );
        assert_ne!(
            witness(&before, "@app.main.show"),
            witness(&after, "@app.main.show")
        );
    }

    #[test]
    fn default_member_edge() {
        let id = "V2-TOOL-witness-default-member-edge";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let twice = identity(&before, "@app.main.Ranked.twice");
        assert!(
            member(&before, "@app.main.caller")
                .choices
                .iter()
                .any(|choice| {
                    choice.kind == EdgeKind::DefaultMember
                        && choice.declaration == twice
                })
        );
        assert_ne!(
            witness(&before, "@app.main.caller"),
            witness(&after, "@app.main.caller")
        );
    }

    #[test]
    fn conformance_edge() {
        let id = "V2-TOOL-witness-conformance-edge";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        let block = identity(&before, "@app.main.Display.impl.\"I32\"");
        assert!(
            member(&before, "@app.main.caller")
                .choices
                .iter()
                .any(|choice| {
                    choice.kind == EdgeKind::Conformance && choice.declaration == block
                })
        );
        let pinned = record(&before, "@app.main.caller")
            .dependencies()
            .iter()
            .find(|dependency| dependency.declaration == block)
            .map(|dependency| dependency.witness.clone());
        assert_eq!(
            pinned,
            Some(witness(&before, "@app.main.Display.impl.\"I32\""))
        );
        assert_ne!(
            witness(&before, "@app.main.caller"),
            witness(&after, "@app.main.caller")
        );
    }

    #[test]
    fn checked_edge_cycle() {
        let witnesses = corpus("V2-TOOL-witness-checked-edge-cycle", "tree");
        let a = identity(&witnesses, "@app.main.a");
        let render = identity(&witnesses, "@app.main.Display.impl.\"I32\".render");
        assert_eq!(witnesses.group(&a), witnesses.group(&render));
        assert!(witnesses.group(&a).is_some());
    }

    #[test]
    fn direct_call_control() {
        let witnesses = corpus("V2-TOOL-witness-direct-call-control", "tree");
        let a = identity(&witnesses, "@app.main.a");
        let render = identity(&witnesses, "@app.main.render");
        assert_eq!(witnesses.group(&a), witnesses.group(&render));
        let group = record(&witnesses, "@app.main.a");
        assert_eq!(group.members().len(), 2);
        assert!(
            group
                .members()
                .iter()
                .all(|member| member.choices.is_empty())
        );
    }

    #[test]
    fn comment_same() {
        let id = "V2-TOOL-witness-comment-same";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_eq!(
            witness(&before, "@app.main.f"),
            witness(&after, "@app.main.f")
        );
    }

    #[test]
    fn escape_differs() {
        let id = "V2-TOOL-witness-escape-differs";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_ne!(
            witness(&before, "@app.main.f"),
            witness(&after, "@app.main.f")
        );
    }

    #[test]
    fn string_line_ending() {
        let id = "V2-TOOL-witness-string-line-ending";
        let (lf, crlf, layout) = (
            corpus(id, "tree"),
            corpus(id, "variant"),
            corpus(id, "layout"),
        );
        let f = "@app.main.f";
        assert_ne!(witness(&lf, f), witness(&crlf, f));
        assert_eq!(witness(&lf, f), witness(&layout, f));
    }

    #[test]
    fn empty_section_same() {
        let id = "V2-TOOL-witness-empty-section-same";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_eq!(
            witness(&before, "@app.main.p"),
            witness(&after, "@app.main.p")
        );
    }

    #[test]
    fn representation_explicit_differs() {
        let id = "V2-TOOL-witness-representation-explicit-differs";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_ne!(
            witness(&before, "@app.main.Id"),
            witness(&after, "@app.main.Id")
        );
    }

    #[test]
    fn doc_indentation_differs() {
        let id = "V2-TOOL-witness-doc-indentation-differs";
        let (before, after) = (corpus(id, "tree"), corpus(id, "variant"));
        assert_ne!(
            witness(&before, "@app.main.f"),
            witness(&after, "@app.main.f")
        );
    }
}

/// The placeholder record of the chapter's witness vector.
fn vector_record() -> WitnessRecord {
    WitnessRecord::new(
        vec![Member {
            path: "@hello.main.main".to_owned(),
            declaration:
                "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
                    .to_owned(),
            body: "proc main returns code: ExitCode do return ExitCode(0u8) endproc"
                .to_owned(),
            uses: Vec::new(),
            choices: Vec::new(),
        }],
        Vec::new(),
    )
    .expect("the placeholder record reads back")
}

/// `ATK-witness-vector-framing`: the canonical bytes and the hash of the
/// chapter's placeholder record are the ones chapter 05 states, and the
/// record of a real `hello` tree's `main` differs from it in `uses` and
/// `dependencies` alone.
#[test]
fn atk_witness_vector_framing() {
    let vector = vector_record();
    let bytes = vector.canonical_bytes();
    assert_eq!(bytes.len(), 255);
    assert!(
        bytes.starts_with("{format = @witness.v2 members = [{path = @hello.main.main")
    );
    assert!(bytes.ends_with("uses = [] choices = []}] dependencies = []}"));
    assert_eq!(
        vector.identity(),
        "sha256:9076ce3d767feabf024770671dd09ada2af942a348e3deea2e860f9e4728e326"
    );
    let read =
        WitnessRecord::decode(None, bytes.as_bytes()).expect("the vector decodes");
    assert_eq!(read, vector);

    let hello = TempDir::project(
        "witness-hello",
        "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} targets = [{name = @hello kind = @lib root = \"src/hello\"}] dependencies = [=]}",
        &[(
            "src/hello/main.vib",
            "use @std.process.ExitCode enduse\n\nproc main\n  returns code: ExitCode\n  do\n    return ExitCode(0u8)\nendproc\n",
        )],
    );
    let witnesses = witnesses_at(hello.path());
    let real = record(&witnesses, "@hello.main.main");
    let [main] = real.members() else {
        panic!("one member: {:#?}", real.members());
    };
    let [placeholder] = vector.members() else {
        panic!("one member");
    };
    assert_eq!(main.path, placeholder.path);
    assert_eq!(main.declaration, placeholder.declaration);
    assert_eq!(main.body, placeholder.body);
    assert!(main.choices.is_empty());
    assert!(!main.uses.is_empty());
    let exit = identity(&witnesses, "@std.process.ExitCode");
    assert!(
        main.uses.iter().all(|used| used.declaration == exit),
        "{:?}",
        main.uses
    );
    assert_eq!(dependencies(&witnesses, "@hello.main.main"), [exit]);
}

/// `ATK-witness-ordinals-after-normalization`: a body with `performs {}`
/// before a bound name and an atom with an escape before another, and the
/// same body formatted, record equal `uses`, each at the ordinal of its
/// token in the canonical text.
#[test]
fn atk_witness_ordinals_after_normalization() {
    let library = "fn helper\n  returns r: I32\n  do\n    return 1i32\nendfn\n\nfn pick\n  takes {a: Atom b: I32}\n  returns r: Atom\n  do\n    return a\nendfn\n";
    let written = "proc p performs {} returns r: Atom do return pick(@k.\"\\u{41}\" helper()) endproc\n";
    let formatted = "proc p\n  returns r: Atom\n  do\n    return pick(@k.\"A\" helper())\nendproc\n";
    let at = |label: &str, text: &str| {
        let tree = project(
            label,
            &[("src/app/main.vib", &format!("{text}\n{library}"))],
        );
        let found = inputs(tree.path());
        assert!(!found.errors, "{label} checks clean");
        let witnesses = witnesses(&found.input, &found.resolution, &found.edges)
            .expect("witnesses");
        member(&witnesses, "@app.main.p").clone()
    };
    let (raw, canonical) = (
        at("witness-raw", written),
        at("witness-formatted", formatted),
    );
    assert!(raw.uses.len() >= 3, "{:?}", raw.uses);
    assert_eq!(raw.body, canonical.body);
    assert_eq!(raw.uses, canonical.uses);
    let helper = raw
        .uses
        .iter()
        .find(|used| {
            tokens(&raw.body).get(usize::try_from(used.token).expect("an index"))
                == Some(&"helper")
        })
        .map(|used| used.token);
    assert_eq!(helper, Some(ordinal(&raw.body, "helper", 0)));
    let pick = ordinal(&raw.body, "pick", 0);
    assert!(raw.uses.iter().any(|used| used.token == pick));
    // The source spelling holds three more tokens before `pick`: the
    // dropped `performs {}`.
    let source_tokens = tokens(written);
    let in_source = source_tokens
        .iter()
        .position(|token| *token == "pick")
        .expect("pick");
    assert_eq!(
        u64::try_from(in_source).expect("an index"),
        pick + 3,
        "the canonical ordinal is the source ordinal less the dropped section"
    );
}

/// `ATK-witness-uses-per-token`: two tokens bound to one declaration are two
/// entries, each at the ordinal of a token of the canonical text that spells
/// the name.
#[test]
fn atk_witness_uses_per_token() {
    let tree = project(
        "witness-per-token",
        &[(
            "src/app/main.vib",
            "fn g\n  returns n: I32\n  do\n    return 1i32\nendfn\n\nfn f\n  returns n: I32\n  do\n    return I32.add(g() g())\nendfn\n",
        )],
    );
    let witnesses = witnesses_at(tree.path());
    let f = member(&witnesses, "@app.main.f");
    let g = identity(&witnesses, "@app.main.g");
    let text = tokens(&f.body);
    let at_g = f
        .uses
        .iter()
        .filter(|used| used.declaration == g)
        .map(|used| used.token)
        .collect::<Vec<_>>();
    assert_eq!(at_g, [ordinal(&f.body, "g", 0), ordinal(&f.body, "g", 1)]);
    for used in &f.uses {
        let token = text
            .get(usize::try_from(used.token).expect("an index"))
            .expect("the ordinal indexes the canonical text");
        assert!(
            token.chars().next().is_some_and(char::is_alphabetic),
            "{token} is a name"
        );
    }
}

/// What the sweep found in one tree: `None` for a tree that has no
/// witnesses (one that is not captured, whose library does not load, or one
/// of whose modules has no canonical form), else the number of its groups.
fn sweep(tree: &Path) -> Result<Option<usize>, String> {
    let Ok(snapshot) = capture(tree) else {
        return Ok(None);
    };
    let Ok(input) = resolve_input(&snapshot) else {
        return Ok(None);
    };
    let resolution = vibra_resolve::resolve(&input);
    let check = check_snapshot(&snapshot, None, &Expectations::default());
    let edges = check
        .check()
        .map(|result| result.checked_edges().to_vec())
        .unwrap_or_default();
    let found = match witnesses(&input, &resolution, &edges) {
        Ok(found) => found,
        Err(
            WitnessError::NoCanonicalForm { .. }
            | WitnessError::DuplicateIdentity { .. },
        ) => {
            return Ok(None);
        }
        Err(error) => return Err(format!("{}: {error}", tree.display())),
    };
    for (at, (group, record)) in found.groups().iter().zip(found.records()).enumerate()
    {
        let own = record.identity();
        if record
            .dependencies()
            .iter()
            .any(|dependency| dependency.witness == own)
        {
            return Err(format!(
                "{}: group {at} names its own witness",
                tree.display()
            ));
        }
        if group.dependencies.iter().any(|later| *later >= at) {
            return Err(format!(
                "{}: group {at} depends on a later group",
                tree.display()
            ));
        }
        for member in record.members() {
            let named = member
                .uses
                .iter()
                .map(|used| &used.declaration)
                .chain(member.choices.iter().map(|choice| &choice.declaration));
            for named in named {
                if found.group(named).is_none() {
                    return Err(format!(
                        "{}: {} names {named}, which is no declaration",
                        tree.display(),
                        member.path
                    ));
                }
            }
        }
    }
    Ok(Some(found.groups().len()))
}

/// `ATK-witness-no-self-dependency`: over every tree of the corpus, no
/// record names its own witness, and every group depends only on earlier
/// groups. The trees are shared among worker threads, each on the command
/// stack.
#[test]
fn atk_witness_no_self_dependency() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let mut trees = Vec::new();
    for prefix in std::fs::read_dir(&cases).expect("the corpus") {
        let prefix = prefix.expect("an entry").path();
        for entry in std::fs::read_dir(&prefix).expect("a prefix") {
            let directory = entry.expect("an entry").path();
            for tree in ["tree", "variant", "layout"] {
                if directory.join(tree).join("project.vibon").is_file() {
                    trees.push(directory.join(tree));
                }
            }
        }
    }
    trees.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers =
        std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    let results: Vec<Result<Option<usize>, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(COMMAND_STACK)
                    .spawn_scoped(scope, || {
                        let mut found = Vec::new();
                        loop {
                            let at =
                                next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(tree) = trees.get(at) else {
                                return found;
                            };
                            found.push(sweep(tree));
                        }
                    })
                    .expect("a worker")
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a worker's trees"))
            .collect()
    });
    let failures: Vec<&String> = results
        .iter()
        .filter_map(|result| result.as_ref().err())
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    let groups: Vec<usize> = results
        .iter()
        .filter_map(|result| result.clone().ok().flatten())
        .collect();
    assert_eq!(results.len(), trees.len());
    assert!(
        groups.len() >= 600,
        "{} of {} trees have witnesses",
        groups.len(),
        trees.len()
    );
    assert!(groups.iter().sum::<usize>() > groups.len());
}

/// `ATK-witness-no-self-dependency-with-edges`: in a tree whose only cycle
/// is closed by a checked edge, the cycle is one group, it is two without
/// the checked edges, and the groups are acyclic.
#[test]
fn atk_witness_no_self_dependency_with_edges() {
    let found = inputs(&case("V2-TOOL-witness-checked-edge-cycle").join("tree"));
    assert!(!found.edges.is_empty());
    let witnesses =
        witnesses(&found.input, &found.resolution, &found.edges).expect("witnesses");
    let a = identity(&witnesses, "@app.main.a");
    let render = identity(&witnesses, "@app.main.Display.impl.\"I32\".render");
    assert_eq!(witnesses.group(&a), witnesses.group(&render));
    for (at, group) in witnesses.groups().iter().enumerate() {
        assert!(group.dependencies.iter().all(|earlier| *earlier < at));
    }
    let spelled = groups(&found.input, &found.resolution, &[]).expect("groups");
    let group_of = |identity: &str| {
        spelled
            .iter()
            .position(|group| group.members.iter().any(|member| member == identity))
    };
    assert!(group_of(&a).is_some());
    assert_ne!(group_of(&a), group_of(&render));
}

/// `ATK-witness-deep-chain`: a chain of 20,000 declarations, each calling the
/// next, has its witnesses computed on a 256 KiB thread.
#[test]
fn atk_witness_deep_chain() {
    const LENGTH: usize = 20_000;
    let mut text = String::new();
    for at in 0..LENGTH {
        let next = if at + 1 == LENGTH {
            "1i32".to_owned()
        } else {
            format!("f{}()", at + 1)
        };
        text.push_str(&format!("fn f{at} returns n: I32 do return {next} endfn\n"));
    }
    let tree = project("witness-chain", &[("src/app/main.vib", &text)]);
    let found = std::thread::Builder::new()
        .stack_size(COMMAND_STACK)
        .spawn({
            let root = tree.path().to_path_buf();
            move || inputs(&root)
        })
        .expect("a thread")
        .join()
        .expect("the check");
    assert!(!found.errors);
    let computed = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn_scoped(scope, || {
                witnesses(&found.input, &found.resolution, &found.edges)
            })
            .expect("a thread")
            .join()
            .expect("no overflow")
    })
    .expect("witnesses");
    let first = identity(&computed, "@app.main.f0");
    let last = identity(&computed, "@app.main.f19999");
    assert!(computed.group(&last) < computed.group(&first));
    let next = identity(&computed, "@app.main.f1");
    assert!(dependencies(&computed, "@app.main.f0").contains(&next));
    assert_eq!(record(&computed, "@app.main.f0").members().len(), 1);
}

/// "A witness follows dependencies", a type in a `let` annotation: the
/// annotation's type is a dependency, and a change of its text changes the
/// witness of the body that names it.
#[test]
fn a_type_in_a_let_annotation_is_a_dependency() {
    let body = "fn f\n  returns n: I32\n  do\n    let s: Score be Score(1i32) endlet\n    return 1i32\nendfn\n";
    let at = |label: &str, score: &str| {
        let tree = project(label, &[("src/app/main.vib", &format!("{score}\n{body}"))]);
        witnesses_at(tree.path())
    };
    let before = at("witness-let-before", "type Score of I32\nendtype\n");
    let after = at(
        "witness-let-after",
        "type Score of I32\n  visibility @private\nendtype\n",
    );
    let score = identity(&before, "@app.main.Score");
    assert!(dependencies(&before, "@app.main.f").contains(&score));
    assert_ne!(
        witness(&before, "@app.main.f"),
        witness(&after, "@app.main.f")
    );
}

/// "Equal witness implies equal meaning", the positive row: imports
/// reordered with their targets kept leave the caller's witness equal, and
/// a declaration laid out on one line has the witness of its formatted form.
#[test]
fn unchanged_bindings_and_layout_keep_the_witness() {
    let library = "fn a\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n\nfn b\n  returns n: I32\n  visibility @public\n  do\n    return 2i32\nendfn\n";
    let caller = "fn f\n  returns n: I32\n  do\n    return I32.sub(x() y())\nendfn\n";
    let at = |label: &str, main: &str| {
        let tree = project(
            label,
            &[("src/app/lib.vib", library), ("src/app/main.vib", main)],
        );
        witness(&witnesses_at(tree.path()), "@app.main.f")
    };
    let written = at(
        "witness-order-written",
        &format!(
            "use @app.lib.a as x enduse\n\nuse @app.lib.b as y enduse\n\n{caller}"
        ),
    );
    let reordered = at(
        "witness-order-reordered",
        &format!(
            "use @app.lib.b as y enduse\n\nuse @app.lib.a as x enduse\n\n{caller}"
        ),
    );
    let one_line = at(
        "witness-order-one-line",
        "use @app.lib.a as x enduse use @app.lib.b as y enduse fn f returns n: I32 do return I32.sub( x( ) y( ) ) endfn\n",
    );
    assert_eq!(written, reordered);
    assert_eq!(written, one_line);
}

/// RQ-12, Q5: a choice made in a test body is a checked edge from the test,
/// so the test's witness lists it, as a function's lists the same choice.
#[test]
fn a_choice_in_a_test_body_is_in_the_tests_witness() {
    let app = "interface Shown\n  visibility @public\n  \
               fn render takes {value: Self} returns text: Str endfn\nendinterface\n\n\
               type User of {name: Str}\n  visibility @public\n  impl Shown\n    \
               fn render takes {value: Self} returns text: Str do\n      \
               return value.name\n    endfn\n  endimpl\nendtype\n\n\
               fn viaStatic takes {u: User} returns text: Str do\n  \
               return Shown.render(u)\nendfn\n";
    let tests = "use @std.assert enduse\n\nuse @app.main.Shown enduse\n\n\
                 use @app.main.User enduse\n\n\
                 test \"renders\" do\n  \
                 assert.true(Equatable.equal(Shown.render(User(name = \"a\")) \"a\"))\nendtest\n";
    let directory = project(
        "witness-test-choice",
        &[("src/app/main.vib", app), ("tests/main.vib", tests)],
    );
    let witnesses = witnesses_at(directory.path());
    let chosen = |path: &str| {
        member(&witnesses, path)
            .choices
            .iter()
            .map(|choice| (choice.kind, choice.declaration.clone()))
            .collect::<Vec<_>>()
    };
    let function = chosen("@app.main.viaStatic");
    assert_eq!(function.len(), 2, "{function:?}");
    let test = chosen("@tests.main.\"renders\"");
    for choice in &function {
        assert!(test.contains(choice), "{choice:?} not in {test:?}");
    }
}
