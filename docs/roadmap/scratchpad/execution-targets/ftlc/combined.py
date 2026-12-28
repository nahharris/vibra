"""Final fresh-process build comparison after reuse.py, in the same lab."""
import csv
from pathlib import Path
import random
import subprocess
import sys

assert not Path(".git").exists() and Path("tree.tar").is_file()
src = Path("crates/vibra-conformance/examples")
prefix = (src / "probe.rs").read_text().split("    let reuse =")[0]
(src / "combined.rs").write_text(prefix + """
    let fast = args[3] != "control";
    vibra_syntax::REUSE.store(fast, std::sync::atomic::Ordering::Relaxed);
    if fast && args[4] != "start" {
        vibra_build::WORKERS.store(6, std::sync::atomic::Ordering::Relaxed);
    }
    if args[3] == "lld" {
        let LinkTools::Msvc(ms) = &mut options.toolchain else { unreachable!() };
        ms.link = args[2].clone().into();
    }
    let start = Instant::now();
    let prepared = prepare(&args[4])?;
    let a = Instant::now();
    let obj = vibra_build::build_object(&prepared, &options.triple).unwrap();
    let b = Instant::now();
    let built = vibra_build::link_object(&prepared.plan().target, &obj, &options).unwrap();
    let end = Instant::now();
    let (expected, _) = reference(&prepared)?;
    let metrics = execute(&built.executable, &expected)?;
    use sha2::{Digest, Sha256};
    let hash = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    println!("{},{},{},{},{},{},{},{}", (a-start).as_micros(), (b-a).as_micros(),
        (end-b).as_micros(), (end-start).as_micros(), hash(obj.as_bytes()),
        hash(expected.as_bytes()), hash(format!("{metrics:?}").as_bytes()),
        hash(&fs::read(&built.executable)?));
    Ok(())
}
""")
subprocess.run(["cargo", "build", "--locked", "--offline", "--release",
                "-p", "vibra-conformance", "--example", "combined"], check=True)
archive, lld = sys.argv[1:]
rng = random.Random(95)
probe = Path("target/release/examples/combined.exe").resolve()
controls = {}
with open("combined.csv", "w", newline="") as f:
    out = csv.writer(f)
    out.writerow("case,round,arm,prepare_us,object_us,link_us,total_us,object_sha256,document_sha256,counters_sha256,exe_sha256".split(","))
    for n in range(12):
        cases = ["start", "tree511", "m3-demo-tests", "array-fold"]
        rng.shuffle(cases)
        for case in cases:
            arms = ["control", "msvc", "lld"]
            rng.shuffle(arms)
            for arm in arms:
                p = subprocess.run([probe, archive, lld, arm, case], text=True, capture_output=True)
                if p.returncode:
                    raise RuntimeError(p.stderr)
                values = p.stdout.strip().split(",")
                assert len(values) == 8 and controls.setdefault(case, values[4:7]) == values[4:7]
                out.writerow([case, n, arm, *values])
            f.flush()
