//! Opt-in local native runner. This executable has no publication operation.

mod session;

use std::ffi::OsString;
use vibra_workspace::{
    Discovery, Expectations, WorkspaceCapture, is_target_atom, run::prepare_target,
};

const USAGE: &str = "usage: vibra-dev [TARGET] [-- ARGS...]";

fn parse(args: &[OsString]) -> Result<(Option<&str>, &[OsString]), String> {
    let (target, rest) = match args.split_first() {
        Some((atom, rest)) if atom.to_str().is_some_and(is_target_atom) => {
            (atom.to_str(), rest)
        }
        _ => (None, args),
    };
    match rest {
        [] => Ok((target, rest)),
        [separator, tail @ ..] if separator == "--" => Ok((target, tail)),
        _ => Err(USAGE.to_owned()),
    }
}

fn diagnostics(items: &[vibra_diagnostics::Diagnostic]) -> String {
    if items.is_empty() {
        return "expected one local binary target".to_owned();
    }
    items
        .iter()
        .map(|item| format!("{} {}", item.code().as_atom(), item.message()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn run() -> Result<i32, String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let root = std::env::current_dir().map_err(|error| error.to_string())?;
    if let [flag, rest @ ..] = args.as_slice()
        && flag == "--session"
    {
        let selector = match rest {
            [] => None,
            [atom] if atom.to_str().is_some_and(is_target_atom) => atom.to_str(),
            _ => return Err("usage: vibra-dev --session [TARGET]".to_owned()),
        };
        return vibra_build::with_function_cache(|| session::serve(&root, selector));
    }
    let (target, tail) = parse(&args)?;
    let capture = WorkspaceCapture::capture(&root, Discovery::Search);
    let snapshot = capture
        .snapshot()
        .ok_or_else(|| diagnostics(&capture.faults_with(Vec::new())))?;
    let prepared = prepare_target(snapshot, target, &Expectations::default())
        .map_err(|failure| diagnostics(&failure.diagnostics))?;
    let status = vibra_build::run_development(&prepared, tail)
        .map_err(|error| error.to_string())?;
    status
        .code()
        .ok_or_else(|| "program terminated without an exit code".to_owned())
}

fn main() {
    let result = std::thread::Builder::new()
        .stack_size(vibra_workspace::COMMAND_STACK)
        .spawn(|| vibra_workspace::with_source_cache(run))
        .map_err(|error| error.to_string())
        .and_then(|job| job.join().map_err(|_| "compiler failed".to_owned()))
        .and_then(|result| result);
    std::process::exit(result.unwrap_or_else(|message| {
        eprintln!("vibra-dev: {message}");
        1
    }));
}

#[test]
fn requires_a_separator_before_application_arguments() {
    let args = ["@app", "--", "--build", "a b"].map(OsString::from);
    assert_eq!(parse(&args), Ok((Some("@app"), &args[2..])));
    assert_eq!(parse(&args[1..]), Ok((None, &args[2..])));
    assert!(parse(&args[2..]).is_err());
    assert!(parse(&["@app".into(), "@other".into()]).is_err());
}
