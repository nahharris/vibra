//! Exercise command dispatch with only an unavailable build service.
//! The standalone test separately checks actual payloads and process exits.

use std::cell::Cell;
use std::ffi::OsString;
use std::path::Path;

use vibra_schema::{CommandOutcome, Payload};
use vibra_workspace::COMMAND_STACK;

use crate::args::parse;
use crate::render::Response;

#[allow(dead_code)]
#[path = "../../../vibra-workspace/tests/it/support.rs"]
mod support;

fn exercise(root: &Path) {
    let requested = Cell::new(0);
    let invoke = |args: &[&str]| {
        let mut line = vec![OsString::from("--format"), OsString::from("json")];
        line.extend(args.iter().map(OsString::from));
        let invocation = parse(&line, root).unwrap();
        crate::dispatch(&invocation, |request| {
            requested.set(requested.get() + 1);
            Response::new(
                request.globals.format,
                request.line.name(),
                CommandOutcome::OperationalFailure,
                Payload::Empty {},
            )
        })
    };
    for args in [&["run"][..], &["test"], &["eval", "@app.math.answer"]] {
        let response = invoke(args);
        assert_eq!(response.result, CommandOutcome::Ok, "{args:?}");
        assert_eq!(requested.get(), 0, "{args:?} tried the build service");
    }
    let response = invoke(&["build"]);
    assert_eq!(response.result, CommandOutcome::OperationalFailure);
    assert_eq!(requested.get(), 1);
}

pub(super) fn project(label: &str) -> support::TempDir {
    let tree = support::TempDir::new(label);
    macro_rules! fixture {
        ($file:literal) => {
            include_str!(concat!(
                "../../../../conformance/cases/TOOL/V2-TOOL-build-default/tree/",
                $file
            ))
        };
    }
    tree.write("project.vibon", fixture!("project.vibon"));
    tree.write("src/app/main.vib", fixture!("src/app/main.vib"));
    tree
}

#[test]
fn only_build_requests_the_native_service() {
    let tree = project("interpreter-dispatch");
    tree.write(
        "src/app/math.vib",
        "fn answer returns n: I32 visibility @public do return 42i32 endfn\n",
    );
    tree.write(
        "tests/math.vib",
        "use @std.assert enduse\n\nuse @app.math enduse\n\n\
         test \"answer\" do assert.equal(42i32 math.answer()) endtest\n",
    );
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(COMMAND_STACK)
            .spawn_scoped(scope, || exercise(tree.path()))
            .unwrap()
            .join()
            .unwrap();
    });
    assert!(!tree.join(".vibra-build").exists());
}
