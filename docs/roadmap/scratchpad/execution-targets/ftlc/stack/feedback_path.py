"""Prototype a deliberately incomplete, non-runnable diagnostic response."""
from schedule import patch

patch("types/src/check/contract.rs", [
    ("    folds(&mut context, &certified, &mut evaluator);", """
    // Research executable only. Do not change obligations, patterns,
    // guard certification, or any command that can emit a program.
    if !std::env::args_os().last().is_some_and(|s| s == "lab-feedback")
        || std::env::args_os().len() != 6
        || !std::env::args_os().skip(1).take(3).eq(
            ["--format", "json", "--workspace"].map(std::ffi::OsString::from))
    {
        folds(&mut context, &certified, &mut evaluator);
    }""")])
patch("cli/src/main.rs", [
    ("    let code = vibra_cli::run(", """
    if arguments.len() == 5 && arguments[0] == "--format" && arguments[1] == "json"
        && arguments[2] == "--workspace" && arguments[4] == "lab-feedback" {
        let mut args = arguments;
        args[4] = "check".into();
        let mut buf = Vec::new();
        let _code = vibra_cli::run(args, &current_directory, &mut buf, std::io::stderr());
        let doc: serde_json::Value = serde_json::from_slice(&buf).expect("check response");
        let partial = serde_json::json!({
            "complete": false, "runnable": false, "deferred": ["constant guard folding"],
            "workspaceRevision": doc["workspaceRevision"], "diagnostics": doc["diagnostics"]
        });
        println!("{}", partial);
        vibra_diagnostics::mark("exit");
        vibra_diagnostics::report();
        std::process::exit(80);
    }
    let code = vibra_cli::run(""")])
