"""A private 'lab-dev' transport for disposable local fixtures only."""
from schedule import patch, Path

p = Path("crates/vibra-build/src/pair.rs")
s = p.read_text()
start = s.index("    let LinkPlan {", s.index("pub(crate) fn produce_with("))
middle = s.index('    vibra_diagnostics::mark("staging");', start)
resume = s.index("    let installed = files.installation()", middle)
end = s.index("    let provenance = platform(", resume)
# Use the exact original pinned archive and post-link validation statements.
# Only the owner of the temporary directory may launch or clean it up.
with p.open("a") as f:
    f.write("""
pub fn lab_dev(prepared: &PreparedTarget, triple: &str, scratch: &Path)
    -> Result<String, BuildError> {
    let plan = plan_link(prepared, triple)?;
""" + s[start:middle].replace("        versions,", "        versions: _,") +
        s[resume:end].replace('    let manifest = pair.join("program.build.vibon");', "") + """
        Ok(digest(&bytes))
    };
    let result = finish();
    let cleanup = files.remove_file(&options.archive);
    result.and_then(|hash| cleanup.map(|()| hash))
}
""")
patch("build/src/lib.rs", [("pub use pair::{", "pub use pair::{lab_dev, ")])
patch("cli/src/lib.rs", [
    ("    let response = match parse(&arguments, current_directory) {", """
    let mut arguments = arguments;
    let dev = arguments.last().is_some_and(|arg| arg == "lab-dev");
    if dev {
        *arguments.last_mut().unwrap() = "build".into();
        DEV.set(std::env::var_os("LAB_SCRATCH").expect("private stage").into()).unwrap();
    }
    let response = match parse(&arguments, current_directory) {"""),
    ("    emit(&response, &mut stdout, &mut stderr,", """
    if let Some(hash) = DEV_IMAGE.get() {
        writeln!(stdout, "{{\\"labImage\\":\\"{hash}\\"}}").unwrap();
        return 0;
    }
    emit(&response, &mut stdout, &mut stderr,""")])
with Path("crates/vibra-cli/src/lib.rs").open("a") as f:
    f.write("""
static DEV: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static DEV_IMAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
""")
patch("cli/src/build.rs", [
    ("    drive(response, snapshot, &prepared, triple, |budget| {", """
    if let Some(scratch) = crate::DEV.get() {
        return match vibra_build::lab_dev(&prepared, triple, scratch) {
            Ok(hash) => { crate::DEV_IMAGE.set(hash).unwrap(); response }
            Err(error) => drive(response, snapshot, &prepared, triple, |_| Err(error)),
        };
    }
    drive(response, snapshot, &prepared, triple, |budget| {""")])
