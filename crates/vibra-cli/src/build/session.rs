//! One process, one root and selector, one successful checked input.
//! Never keep authority, open streams, a running interpreter or a file hold.

use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::Path;
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, run::TargetSession};

fn request(
    session: &mut TargetSession,
    root: &Path,
    command: &str,
) -> Result<Value, String> {
    if !matches!(command, "prepare" | "interpret" | "native" | "worker") {
        return Err("expected prepare, interpret, native or worker".into());
    }
    let capture = WorkspaceCapture::capture(root, Discovery::Search);
    let snapshot = capture
        .snapshot()
        .ok_or_else(|| super::diagnostics(&capture.faults_with(Vec::new())))?;
    let (target, reused) = session
        .prepare(snapshot, &Expectations::default())
        .map_err(|failure| super::diagnostics(&failure.diagnostics))?;
    let exit =
        if command == "prepare" {
            None
        } else {
            if !target.shape.leaves.is_empty() {
                return Err("session execution requires a grant-free entry".into());
            }
            if command == "interpret" {
                let outcome = target.interpret_local();
                Some(i32::from(
                    outcome.application_code.ok_or_else(|| outcome.document())?,
                ))
            } else {
                let status = if command == "worker" {
                    vibra_build::run_worker(target)
                } else {
                    vibra_build::run_development(target, &[])
                }
                .map_err(|e| e.to_string())?;
                Some(status.code().ok_or_else(|| {
                    "program terminated without an exit code".to_owned()
                })?)
            }
        };
    Ok(
        json!({"version":1,"ok":true,"revision":target.header.revision,"reused":reused,"exit":exit}),
    )
}

pub(super) fn serve(root: &Path, selector: Option<&str>) -> Result<i32, String> {
    // Scope declaration reuse to this loop. Capture, layout, admission and
    // startup still run against current inputs when the target changes.
    let checks = vibra_workspace::CheckSession::open();
    let mut session = TargetSession::new(selector);
    let input = io::stdin();
    let mut reader = input.lock();
    let mut out = io::stdout().lock();
    let mut line = String::new();
    loop {
        line.clear();
        if std::io::Read::take(&mut reader, 65)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Ok(0);
        }
        if line.len() > 64 {
            return Err("session request exceeds 64 bytes".to_owned());
        }
        let command = line.trim_end_matches(['\r', '\n']);
        let result = request(&mut session, root, command).unwrap_or_else(|e| {
            session = TargetSession::new(selector);
            checks.forget();
            json!({"version":1,"ok":false,"error":e})
        });
        writeln!(out, "{result}")
            .and_then(|()| out.flush())
            .map_err(|e| e.to_string())?;
    }
}
