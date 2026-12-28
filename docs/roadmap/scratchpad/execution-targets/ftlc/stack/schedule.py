"""Apply to the disposable M3 archive after publication.py. No production feature."""
from pathlib import Path

assert __debug__ and not Path(".git").exists() and Path("tree.tar").exists()


def patch(file, replacements):
    p = Path("crates/vibra-" + file)
    s = p.read_text()
    for old, new in replacements:
        assert s.count(old) == 1, (file, old, s.count(old))
        s = s.replace(old, new)
    p.write_text(s)


if __name__ == "__main__":
    patch("types/src/check/mod.rs", [
        ("pub struct CheckResult {", """pub struct CheckResult {
    pub resolved_input: Option<Arc<(ResolveInput, vibra_resolve::Resolution)>>,"""),
        ("interpret_invalid_input: false,", "resolved_input: None,\n            interpret_invalid_input: false,"),
        ("    result.resolved = true;", """    if !result.targets.is_empty() && std::env::var_os("LAB_RETAIN").is_some() {
        result.resolved_input = Some(Arc::new((input.clone(), resolution)));
    }
    result.resolved = true;""")])
    patch("types/src/check/lower.rs", [("interpret_invalid_input: false,",
                                         "resolved_input: None,\n        interpret_invalid_input: false,")])
    patch("workspace/src/identity/evidence.rs", [
        ('vibra_diagnostics::mark("ev_inputs");\n    let resolution = vibra_resolve::resolve(&input);', """vibra_diagnostics::mark("ev_inputs");
    let rebuilt;
    let hit = checked.resolved_input.as_deref().filter(|(original, _)| original == &input);
    let resolution = if let Some((_, graph)) = hit {
        graph
    } else {
        rebuilt = vibra_resolve::resolve(&input);
        &rebuilt
    };
    eprintln!("LAB reuse {}", u8::from(hit.is_some()));""")])
    patch("build/src/pair.rs", [
        ("produce_with(snapshot, scratch, plan)", "produce_with(snapshot, scratch, plan, None)"),
        ("    plan: LinkPlan<'_>,", """    plan: LinkPlan<'_>,
    early: Option<Result<(vibra_workspace::identity::build::BuildIdentity, String), &'static str>>,"""),
        ("prepared.build_evidence(snapshot).map_err(mismatch)?",
         "early.unwrap_or_else(|| prepared.build_evidence(snapshot)).map_err(mismatch)?")])
    patch("workspace/src/run.rs", [("    pub fn build_evidence(", """
    pub fn evidence_job<'a>(&'a self, snapshot: &'a SourceSnapshot)
        -> impl FnOnce() -> Result<(BuildIdentity, String), &'static str> + Send + 'a {
        let build = PreparedBuild {
            snapshot, header: &self.header, plan: self.plan(), ceiling: self.ceiling(),
            program: &self.program, sources: &self.sources,
        };
        let facts = PreparedEvidence {
            snapshot, sources: &self.sources, check: self.check.check(),
            entries: self.check.entries(), covered: self.check.covered(),
            facts: &self.facts, approvals: &self.approvals,
        };
        move || Ok((build_identity(&build)?, evidence(&facts).map_err(|error| error.reason())?))
    }
    pub fn build_evidence(""")])
    patch("build/src/system.rs", [
        ("    let plan = pair::plan_link(prepared, triple)?;", """    let clock = std::time::Instant::now();
    let (plan, early) = std::thread::scope(|scope| {
        let work = std::env::var_os("LAB_OVERLAP").and_then(|_| {
            std::thread::Builder::new().stack_size(32 * 1024 * 1024)
                .spawn_scoped(scope, prepared.evidence_job(snapshot)).ok()
        });
        let plan = pair::plan_link(prepared, triple);
        let early = work.and_then(|task| task.join().ok());
        (plan, early)
    });
    eprintln!("LAB overlapped {}", u8::from(early.is_some()));
    eprintln!("LAB plan_ns {}", clock.elapsed().as_nanos());
    let plan = plan?;"""),
        ("pair::produce_with(snapshot, &work, plan)", "pair::produce_with(snapshot, &work, plan, early)")])
