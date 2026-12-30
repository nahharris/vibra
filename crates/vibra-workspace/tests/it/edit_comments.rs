//! Which comments an edit takes with a form, for every edit
//! (`docs/spec/01-source-language.md`, "Canonical format": "a blank line
//! written after an own-line comment is kept as one blank line").
//!
//! An own-line comment belongs to the form that follows it exactly when no
//! blank line stands between them. A comment a blank line separates from
//! what follows belongs to no form and keeps its place among its
//! container's forms, a file's header included. An operation that moves,
//! replaces, or removes a form takes the comments that belong to it and no
//! other; an insert goes before the comments of the form it precedes.

use vibra_workspace::edit::plan::{AtomText, Operation};
use vibra_workspace::edit::{Planned, Proposal, plan};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::support::TempDir;

const PROJECT: &str = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}\n";

const MAIN: &str = "src/app/main.vib";

const MODEL: &str = "type Cents of I32\n  visibility @public\nendtype\n";

fn atom(text: &str) -> AtomText {
    AtomText::parse(text).expect("an atom")
}

/// The proposal of `operations` against a tree of `files` beside the
/// project file.
fn proposal(label: &str, files: &[(&str, &str)], operations: &[Operation]) -> Proposal {
    let tree = TempDir::new(label);
    tree.write("project.vibon", PROJECT);
    for (path, text) in files {
        tree.write(path, text);
    }
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    match plan(&capture, operations).expect("an answer") {
        Planned::Plan(proposal) => *proposal,
        other => panic!("{label}: no plan: {other:?}"),
    }
}

/// The text `proposal` stages at `path`.
fn staged(proposal: &Proposal, path: &str) -> String {
    let bytes = proposal
        .overlay
        .get(path)
        .cloned()
        .flatten()
        .unwrap_or_else(|| panic!("{path} is not written"));
    String::from_utf8(bytes).expect("UTF-8")
}

/// Two functions under a header a blank line separates from the first,
/// which a comment stands directly before.
const TWO_FUNCTIONS: &str = "// Header.

// Above f.
fn f
  returns r: I32
  do
    return 1i32
endfn

fn g
  returns r: I32
  do
    return 2i32
endfn
";

/// Row 1, `imports`: a header a blank line separates from unsorted imports
/// stays first; a comment directly above an import moves with it; a comment
/// between two imports that a blank line separates from both keeps its
/// place among them.
#[test]
fn the_header_stays_first_and_a_comment_moves_with_its_import() {
    let main = "// Header.

use @std.str enduse

// Free between imports.

// The model.
use @app.model enduse

fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
";
    let proposal = proposal(
        "comments-imports",
        &[(MAIN, main), ("src/app/model.vib", MODEL)],
        &[Operation::Imports {
            path: MAIN.to_owned(),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "// Header.

// The model.
use @app.model enduse

// Free between imports.

use @std.str enduse

fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
"
    );
}

/// Row 1, `imports`: with no blank line, the header belongs to the first
/// import and moves with it.
#[test]
fn a_header_directly_above_the_first_import_moves_with_it() {
    let main = "// Header.
use @std.str enduse

use @app.model enduse

fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
";
    let proposal = proposal(
        "comments-imports-attached",
        &[(MAIN, main), ("src/app/model.vib", MODEL)],
        &[Operation::Imports {
            path: MAIN.to_owned(),
        }],
    );
    assert!(
        staged(&proposal, MAIN).starts_with(
            "use @app.model enduse\n\n// Header.\nuse @std.str enduse\n\n"
        ),
        "{}",
        staged(&proposal, MAIN)
    );
}

/// Row 2, `remove` of a module's first declaration: the header stays; the
/// comment directly above the declaration goes with it.
#[test]
fn removing_the_first_declaration_keeps_the_header_and_takes_its_comment() {
    let proposal = proposal(
        "comments-remove",
        &[(MAIN, TWO_FUNCTIONS)],
        &[Operation::Remove {
            subject: atom("@app.main.f"),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "// Header.

fn g
  returns r: I32
  do
    return 2i32
endfn
"
    );
}

/// Row 3, `replace` of that declaration: the header stays; the comment
/// directly above is replaced with the node.
#[test]
fn replacing_the_first_declaration_keeps_the_header_and_replaces_its_comment() {
    let proposal = proposal(
        "comments-replace",
        &[(MAIN, TWO_FUNCTIONS)],
        &[Operation::Replace {
            subject: atom("@app.main.f"),
            text: "// New.\nfn f returns r: I32 do return 3i32 endfn".to_owned(),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "// Header.

// New.
fn f
  returns r: I32
  do
    return 3i32
endfn

fn g
  returns r: I32
  do
    return 2i32
endfn
"
    );
}

/// Row 4, `rename`: it changes tokens only; the header and the comment
/// directly above stay as written.
#[test]
fn a_rename_leaves_every_comment_in_place() {
    let proposal = proposal(
        "comments-rename",
        &[(MAIN, TWO_FUNCTIONS)],
        &[Operation::Rename {
            subject: atom("@app.main.f"),
            name: "one".to_owned(),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        TWO_FUNCTIONS.replace("fn f\n", "fn one\n")
    );
}

/// Row 4, `fix`: the `@std.assert` import inserted into a test module goes
/// before the comments of the form it precedes. A header a blank line
/// separates from the first form belongs to none, so the import goes after
/// it; a header directly above the first form belongs to that form, so the
/// import goes above it.
#[test]
fn the_assert_import_goes_after_a_free_header_and_above_an_attached_one() {
    let fix = Operation::Fix {
        subject: atom("@tests.main.\"runs\""),
    };
    let free = proposal(
        "comments-fix-free",
        &[
            (
                "tests/main.vib",
                "// Header.\n\ntest \"runs\"\n  do\nendtest\n",
            ),
            ("src/app/model.vib", MODEL),
        ],
        std::slice::from_ref(&fix),
    );
    assert_eq!(
        staged(&free, "tests/main.vib"),
        "// Header.\n\nuse @std.assert enduse\n\ntest \"runs\"\n  do\nendtest\n"
    );
    let attached = proposal(
        "comments-fix-attached",
        &[
            (
                "tests/main.vib",
                "// Header.\ntest \"runs\"\n  do\nendtest\n",
            ),
            ("src/app/model.vib", MODEL),
        ],
        &[fix],
    );
    assert_eq!(
        staged(&attached, "tests/main.vib"),
        "use @std.assert enduse\n\n// Header.\ntest \"runs\"\n  do\nendtest\n"
    );
}

/// A type with a comment that belongs to no member, then a member a comment
/// stands directly before.
const MEMBERS: &str = "type User of {name: Str}
  // About the members.

  // Above size.
  fn size
    takes {user: Self}
    returns n: I32
    do
      return 0i32
  endfn

  fn other
    takes {user: Self}
    returns n: I32
    do
      return 1i32
  endfn
endtype
";

/// Row 5, inside a type, `remove` of a member: the free comment stays; the
/// comment directly above the member goes with it. The canonical format keeps
/// no blank line inside a construct, so the printed comment then stands
/// directly before the next member.
#[test]
fn removing_a_member_keeps_a_free_comment_and_takes_its_own() {
    let proposal = proposal(
        "comments-member-remove",
        &[(MAIN, MEMBERS)],
        &[Operation::Remove {
            subject: atom("@app.main.User.size"),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "type User of {name: Str}
  // About the members.
  fn other
    takes {user: Self}
    returns n: I32
    do
      return 1i32
  endfn
endtype
"
    );
}

/// Row 5, inside a type, `replace` of a member: the free comment stays; the
/// comment directly above the member is replaced with the node.
#[test]
fn replacing_a_member_keeps_a_free_comment_and_replaces_its_own() {
    let proposal = proposal(
        "comments-member-replace",
        &[(MAIN, MEMBERS)],
        &[Operation::Replace {
            subject: atom("@app.main.User.size"),
            text: "fn size takes {user: Self} returns n: I32 do return 2i32 endfn"
                .to_owned(),
        }],
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "type User of {name: Str}
  // About the members.
  fn size
    takes {user: Self}
    returns n: I32
    do
      return 2i32
  endfn
  fn other
    takes {user: Self}
    returns n: I32
    do
      return 1i32
  endfn
endtype
"
    );
}
