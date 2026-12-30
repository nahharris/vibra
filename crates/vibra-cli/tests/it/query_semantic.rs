//! `vibra query` with the semantic members (M3 step 16): every envelope
//! validates against the command-result schema with the six members'
//! `$defs`, whatever status each field has (`docs/spec/05-tooling.md`,
//! "Structural position and semantic envelope"; Q32, Q33).

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, envelope_in};

const MAIN: &str = "fn double takes {n: I32} returns r: I32 do\n  return (I32.add n n)\nendfn\n\n\
                    fn main returns r: I32 do\n  let a be 1i32 endlet\n  // the answer\n  \
                    return (double 21i32)\nendfn\n";

const BROKEN: &str = "fn bad returns r: I32 do\n  return (double \"x\")\nendfn\n\n\
                      fn double takes {n: I32} returns r: I32 do return n endfn\n";

const SHAPES: &str = "type Shape\n  case circle {radius: F64}\n  case empty\nendtype\n\n\
                      fn area takes {s: Shape} returns out: F64 do\n  return match s\n    \
                      case (Shape.circle radius = r) r\n    case (Shape.empty) 0.0f64\n  \
                      endmatch\nendfn\n";

const PLANS: &str = "proc log takes {n: I32} returns r: I32 do\n  return n\nendproc\n\n\
                     proc run returns r: I32 do\n  return await (log 2i32)\nendproc\n";

const GUARDS: &str = "fn f takes {x: I32} returns r: I32 requires (Ordered.greater x 0i32) do \
                      return x endfn\nfn g takes {y: I32} returns r: I32 do return (f y) endfn\n";

const MODEL: &str = "type Celsius of I32\n  visibility @public\n  representation @private\nendtype\n\n\
                     fn first(T) takes {xs: (List T)} returns n: U64 do\n  return (List.length xs)\nendfn\n";

const ALL: &str = "context,source,signature,type,visibility,diagnostics";

fn library(label: &str, broken: bool) -> TempDir {
    let mut files = vec![
        ("src/app/main.vib", MAIN),
        ("src/app/shapes.vib", SHAPES),
        ("src/app/plans.vib", PLANS),
        ("src/app/model.vib", MODEL),
    ];
    if broken {
        files.push(("src/app/broken.vib", BROKEN));
    } else {
        files.push(("src/app/guards.vib", GUARDS));
    }
    TempDir::project(label, LIBRARY, &files)
}

fn position(file: &str, text: &str, needle: &str, delta: usize) -> String {
    let offset = text.find(needle).expect("the needle") + delta;
    format!("src/app/{file}:{offset}")
}

/// Every subject answers exit 0 with all six members, and its envelope
/// validates ([`envelope_in`] checks it against the schema): positions with
/// exact, recovered, and unavailable fields, in trivia, at an application,
/// a plan, a pattern, an obligation, and an open type; entities of each
/// kind; and slots. `signature` has the same four fields at each (Q33: a
/// member's shape is one `$defs` entry).
#[test]
fn every_envelope_validates() {
    for broken in [false, true] {
        let directory = library(&format!("cli-semantic-{broken}"), broken);
        let mut subjects = vec![
            position("main.vib", MAIN, "21i32", 0),
            position("main.vib", MAIN, "double(21i32)", 6),
            position("main.vib", MAIN, "answer", 0),
            position("main.vib", MAIN, "a be", 0),
            position("shapes.vib", SHAPES, "circle(radius", 6),
            position("plans.vib", PLANS, "log(2i32)", 3),
            position("model.vib", MODEL, "xs)\nendfn", 0),
            "@app.main.double".to_owned(),
            "@app.main.double.do".to_owned(),
            "@app.model.Celsius".to_owned(),
            "@app.shapes.Shape".to_owned(),
            "@app.plans.log".to_owned(),
            "@app.main".to_owned(),
        ];
        if broken {
            subjects.push(position("broken.vib", BROKEN, "double(\"x\")", 6));
            subjects.push("@app.broken.bad".to_owned());
        } else {
            subjects.push(position("guards.vib", GUARDS, "f(y)", 1));
        }
        for subject in subjects {
            let (code, document) = envelope_in(
                directory.path(),
                &["--format", "json", "query", &subject, "--include", ALL],
            );
            assert_eq!(code, 0, "{subject}: {document}");
            let metadata = &document["payload"]["metadata"];
            for member in [
                "context",
                "source",
                "signature",
                "type",
                "visibility",
                "diagnostics",
            ] {
                assert_ne!(metadata[member], Value::Null, "{subject} {member}");
            }
            let fields = metadata["signature"].as_object().map(|fields| {
                fields
                    .keys()
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>()
            });
            assert_eq!(
                fields,
                Some(
                    ["declaration", "application", "pattern", "obligations"]
                        .map(str::to_owned)
                        .into()
                ),
                "{subject}: one shape of signature for every subject"
            );
        }
    }
}

/// The fields of one node keep their own statuses in the JSON: at
/// `double("x")`, the role is exact, the observed type recovered, and the
/// application unavailable with a `null` value.
#[test]
fn one_node_holds_three_statuses() {
    let directory = library("cli-semantic-mixed", true);
    let subject = position("broken.vib", BROKEN, "double(\"x\")", 6);
    let (code, document) = envelope_in(
        directory.path(),
        &["--format", "json", "query", &subject, "--include", ALL],
    );
    assert_eq!(code, 0, "{document}");
    let metadata = &document["payload"]["metadata"];
    assert_eq!(
        metadata["context"]["role"],
        json!({"status": "exact", "value": "@application"})
    );
    assert_eq!(
        metadata["type"]["observedType"],
        json!({"status": "recovered", "value": "@i32"})
    );
    assert_eq!(
        metadata["signature"]["application"],
        json!({"status": "unavailable", "value": null})
    );
}
