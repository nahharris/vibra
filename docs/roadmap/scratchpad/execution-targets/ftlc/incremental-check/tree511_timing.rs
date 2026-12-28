// The timing of `tree511` after one-literal edits, alone and in a session.
//
// This is no file of the crate. The architecture tests refuse time, file,
// and environment reads in `crates/vibra-types/src`, test code included, so
// the timing lives here. To run it, append this file to a DISPOSABLE copy of
// `crates/vibra-types/src/check/tests/incremental.rs` and discard the copy
// afterwards; `README.md` beside this file has the commands.

use std::time::Instant;

/// The median of `times`, in milliseconds.
fn median(times: &[f64]) -> f64 {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Times the check of `tree511` after one-literal edits, alone and in a
/// session: `docs/roadmap/scratchpad/execution-targets/ftlc/incremental-check`
/// says how to run it and holds what it measured. `VIBRA_TREE511` names the
/// module, `VIBRA_INCREMENTAL_ROUNDS` the number of edits (40 by default),
/// and `VIBRA_INCREMENTAL_CSV` a file that takes one line per check.
#[test]
#[ignore = "a timing: run it in release with VIBRA_TREE511 set"]
fn tree511_one_literal_edits() -> Result<(), String> {
    let path = std::env::var("VIBRA_TREE511")
        .map_err(|error| format!("VIBRA_TREE511: {error}"))?;
    let original = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let rounds = std::env::var("VIBRA_INCREMENTAL_ROUNDS")
        .ok()
        .and_then(|rounds| rounds.parse::<usize>().ok())
        .unwrap_or(40);
    let entry = "@app.main.main";
    let target = TargetEntry::new(
        "project.vibon",
        Some(DataReference::new(entry, ByteSpan::new(0, entry.len()))),
        Vec::new(),
    );
    let run = |source: &str| -> Result<(CheckResult, f64), String> {
        let input = super::input(&[("@app", UnitKind::Bin, &[("@app.main", source)])])?;
        let start = Instant::now();
        let result = vibra_syntax::with_source_cache(|| {
            without_facts(|| {
                check_targets(
                    &input,
                    &["@app".to_owned()],
                    std::slice::from_ref(&target),
                )
            })
        });
        Ok((result, start.elapsed().as_secs_f64() * 1e3))
    };
    // Each step changes the literal of one leaf of the step before it: the
    // leaves in turn, there and back.
    let mut steps = vec![original.clone()];
    let mut text = original;
    for round in 0..rounds {
        let leaf = 511 - (round / 2) * 37 % 256;
        text = if round % 2 == 0 {
            edit(
                &text,
                &format!("(x {leaf}u64)"),
                &format!("(x {}u64)", leaf - 1),
            )?
        } else {
            steps
                .get(steps.len().saturating_sub(2))
                .cloned()
                .ok_or("no step to return to")?
        };
        steps.push(text.clone());
    }
    let mut lines = vec!["step,mode,ms,fallback,resolution,checked,reused".to_owned()];
    let mut before = Vec::new();
    let mut pictures = Vec::new();
    for (index, source) in steps.iter().enumerate() {
        let (result, time) = run(source)?;
        if result.has_errors() {
            return Err(format!("step {index}: {:#?}", result.diagnostics()));
        }
        lines.push(format!("{index},alone,{time:.3},,,,"));
        if index > 0 {
            before.push(time);
        }
        pictures.push(picture(&result));
    }
    let session = CheckSession::open();
    let mut after = Vec::new();
    for (index, (source, alone)) in steps.iter().zip(&pictures).enumerate() {
        let (result, time) = run(source)?;
        let report = session.last().ok_or("the session has no report")?;
        lines.push(format!(
            "{index},session,{time:.3},{},{},{},{}",
            report
                .fallback()
                .map_or_else(String::new, |fallback| format!("{fallback:?}")),
            report.resolution_reused(),
            report.units_checked(),
            report.units_reused(),
        ));
        let found = picture(&result);
        if found != *alone {
            return Err(format!(
                "step {index} differs {}",
                difference(&found, alone)
            ));
        }
        if index > 0 {
            assert_eq!(report.fallback(), None, "step {index}: {report:?}");
            assert_eq!(report.units_checked(), 1, "step {index}: {report:?}");
            assert!(report.resolution_reused(), "step {index}: {report:?}");
            after.push(time);
        }
    }
    let summary = format!(
        "tree511 one-literal edits: {} checks; alone median {:.3} ms, min {:.3} ms; \
         in a session median {:.3} ms, min {:.3} ms",
        before.len(),
        median(&before),
        before.iter().copied().fold(f64::INFINITY, f64::min),
        median(&after),
        after.iter().copied().fold(f64::INFINITY, f64::min),
    );
    println!("{summary}");
    if let Ok(csv) = std::env::var("VIBRA_INCREMENTAL_CSV") {
        std::fs::write(&csv, lines.join("\n") + "\n")
            .map_err(|error| format!("{csv}: {error}"))?;
    } else {
        println!("{}", lines.join("\n"));
    }
    Ok(())
}
