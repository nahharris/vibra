"""Second experiment, after paired.csv. Run only in the disposable copy."""
from pathlib import Path

here = Path(__file__).resolve().parent
assert not Path(".git").exists() and Path("tree.tar").is_file()
doc = Path("crates/vibra-syntax/src/document.rs")
probe = Path("crates/vibra-conformance/examples/probe.rs")
s = doc.read_text()
s = s.replace("root: Option<CstNode>,", "root: Option<std::sync::Arc<CstNode>>,", 1)
s = s.replace("            root,\n            diagnostics,", "            root: root.map(std::sync::Arc::new),\n            diagnostics,", 1)
s = s.replace("pub const fn root(", "pub fn root(").replace("self.root.as_ref()", "self.root.as_deref()")
at = s.index("    let (text, mut diagnostics)", s.index("pub fn parse_source_with("))
doc.write_text(s[:at] + (here / "reuse.rs").read_text() + "\n" + s[at:])
with (doc.parent / "lib.rs").open("a") as f:
    f.write("\npub static REUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\n")
s = probe.read_text().split("    let original =")[0]
probe.write_text(s + """
    let reuse = args[3] == "reuse";
    vibra_syntax::REUSE.store(reuse, std::sync::atomic::Ordering::Relaxed);
    let start = Instant::now();
    let prepared = prepare(&args[4])?;
    let first = start.elapsed();
    let now = Instant::now();
    let warm = prepare(&args[4])?;
    let again = now.elapsed();
    let obj = vibra_build::build_object(&prepared, &options.triple).unwrap();
    assert_eq!(obj, vibra_build::build_object(&warm, &options.triple).unwrap());
    let (expected, _) = reference(&prepared)?;
    let built = vibra_build::link_object(&prepared.plan().target, &obj, &options).unwrap();
    let metrics = execute(&built.executable, &expected)?;
    use sha2::{Digest, Sha256};
    let hash = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    println!("{},{},{},{},{}", first.as_micros(), again.as_micros(), hash(obj.as_bytes()),
        hash(expected.as_bytes()), hash(format!("{metrics:?}").as_bytes()));
    Ok(())
}
""")
