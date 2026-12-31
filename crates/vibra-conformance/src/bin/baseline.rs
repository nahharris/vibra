//! Measure the native M2 fixtures. See evidence/17-baseline-tool.md.
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};
use vibra_build::{
    ArchiveProfile, BuildOptions, LinkTools, build_target, native_target,
};
use vibra_conformance::differential::{Quota, counters, run_native};
use vibra_host::world::WorldDriver;
use vibra_interp::MemoryBudget;
use vibra_workspace::run::{PreparedTarget, prepare_target};
use vibra_workspace::{
    Discovery, Expectations, HostWorld, Mode, RealTree, SourceSnapshot,
};

const PROGRAMS: [&str; 11] = [
    "start",
    "effectful-walk",
    "float-to-str",
    "nested-value-5000",
    "array-fold",
    "dict-insert",
    "non-tail-depth",
    "deep-tail-walk",
    "m3-demo-tests",
    "text-concat",
    "tail-loop",
];
const WORLD: &[u8] = b"{format = @hostWorld.v2}";
type Metrics = BTreeMap<String, u64>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn prepare(name: &str) -> Result<PreparedTarget> {
    let root = env::current_dir()?.join("examples/m2-baseline").join(name);
    let captured = SourceSnapshot::capture(
        &RealTree::new(),
        &root,
        Discovery::Exact,
        Mode::Shared,
    );
    if let Some(hold) = captured.hold {
        hold.release();
    }
    let snapshot = captured.snapshot.map_err(|errors| format!("{errors:?}"))?;
    prepare_target(&snapshot, None, &Expectations::default())
        .map_err(|end| format!("{:?}", end.diagnostics).into())
}

fn reference(target: &PreparedTarget) -> Result<(String, Metrics)> {
    let mut entry = target.interpreter(MemoryBudget::DEFAULT);
    let outcome = target.run_with(
        &mut WorldDriver::new(&HostWorld::default()),
        &mut entry,
        |driver| {
            let out = driver.output();
            (out.stdout.to_vec(), out.stderr.to_vec())
        },
    );
    if outcome.application_code != Some(0) {
        return Err(format!("interpreter failed: {}", outcome.document()).into());
    }
    let stats = entry.instrumentation().ok_or("entry never returned")?;
    Ok((
        outcome.document(),
        Metrics::from([
            ("interpreter.reductions".into(), stats.reduction_count),
            ("interpreter.allocations".into(), stats.allocation_count),
            ("interpreter.peakBytes".into(), stats.peak_memory_bytes),
        ]),
    ))
}

fn execute(path: &Path, expected: &str) -> Result<Metrics> {
    let obs = run_native(path, WORLD, Quota::Unbounded, Duration::from_secs(120))
        .map_err(|e| format!("{e:?}"))?;
    if obs.document.as_deref() != Some(expected) {
        return Err(format!("expected {expected}, observed {:?}", obs.document).into());
    }
    let process = obs.process.ok_or("no process")?;
    let entry = counters(&process.stderr)?
        .entry
        .ok_or("no entry counters")?;
    let mut metrics = Metrics::from([
        ("peakFrames".into(), entry.peak_frames),
        ("peakLiveBytes".into(), entry.peak_live),
        ("charged".into(), entry.charged),
    ]);
    metrics.extend(
        entry
            .routines
            .into_iter()
            .map(|(k, v)| (format!("calls.{k}"), v)),
    );
    Ok(metrics)
}

fn median(mut samples: [Duration; 11]) -> u64 {
    samples.sort_unstable();
    samples[5].as_micros() as u64
}

fn measure(
    name: &str,
    options: &BuildOptions,
    write: bool,
) -> Result<(Metrics, Metrics)> {
    let target = prepare(name)?;
    let (expected, mut exact) = reference(&target)?;
    let build = || build_target(&target, options).map_err(|e| format!("{e:?}"));
    let built = build()?;
    let native = execute(&built.executable, &expected)?;
    let bytes = fs::metadata(&built.object)?.len();
    let mut times = Metrics::new();
    if write {
        let mut builds = [Duration::ZERO; 11];
        let mut runs = builds;
        // Run the same already validated executable throughout. Re-linking
        // between samples would give every launch a newly written image.
        for run_time in &mut runs {
            let now = Instant::now();
            let actual = execute(&built.executable, &expected)?;
            *run_time = now.elapsed();
            compare(&native, &actual)?;
        }
        for build_time in &mut builds {
            let now = Instant::now();
            let built = build()?;
            *build_time = now.elapsed();
            if fs::metadata(&built.object)?.len() != bytes {
                return Err("object size changed".into());
            }
        }
        times.insert("buildUs".into(), median(builds));
        times.insert(
            if name == "start" { "startUs" } else { "runUs" }.into(),
            median(runs),
        );
    }
    exact.insert("objectBytes".into(), bytes);
    exact.extend(native);
    Ok((exact, times))
}

fn compare(expected: &Metrics, actual: &Metrics) -> Result<()> {
    let mut errors = vec![];
    for key in expected
        .keys()
        .chain(actual.keys())
        .collect::<BTreeSet<_>>()
    {
        if expected.get(key) != actual.get(key) {
            errors.push(format!(
                "{key}: expected {:?}, got {:?}",
                expected.get(key),
                actual.get(key)
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n").into())
    }
}

fn parse(text: &str) -> Result<Metrics> {
    let mut metrics = Metrics::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let (key, value) = line.rsplit_once('\t').ok_or("malformed baseline")?;
        if metrics.insert(key.into(), value.parse()?).is_some() {
            return Err(format!("duplicate {key}").into());
        }
    }
    Ok(metrics)
}

fn version(tool: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(tool).args(args).output()?;
    if !output.status.success() {
        return Err(format!("{tool} failed").into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn metadata(tools: &LinkTools, profile: &str) -> Result<String> {
    let cpu = match env::consts::OS {
        "windows" => env::var("PROCESSOR_IDENTIFIER")?,
        "macos" => version("sysctl", &["-n", "machdep.cpu.brand_string"])?,
        _ => fs::read_to_string("/proc/cpuinfo")?
            .lines()
            .find_map(|line| {
                line.strip_prefix("model name")
                    .and_then(|s| s.split_once(':'))
                    .map(|(_, v)| v.trim().to_owned())
            })
            .ok_or("unknown processor")?,
    };
    let system = if cfg!(windows) {
        version(
            "powershell.exe",
            &[
                "-NoProfile",
                "-Command",
                "[Environment]::OSVersion.VersionString",
            ],
        )?
    } else {
        version("uname", &["-sr"])?
    };
    let linker = match tools {
        LinkTools::Msvc(t) => format!("MSVC {} SDK {}", t.msvc_version, t.sdk_version),
        LinkTools::Cc(t) => t.version.clone(),
    };
    let rust = version("rustc", &["--version"])?;
    let commit = version("git", &["rev-parse", "HEAD"])?;
    let tool = if cfg!(debug_assertions) {
        "dev"
    } else {
        "release"
    };
    Ok(format!(
        "# {commit}\n# {cpu}\n# {system}\n# {rust}\n# {linker}\n# tool {tool}, harness {profile}\n"
    ))
}

fn run() -> Result<()> {
    let target = native_target()
        .map_err(|reason| format!("NOT RUN on {}: {reason}", env::consts::OS))?;
    let triple = target.triple();
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let [mode, archive] = args.as_slice() else {
        return Err("usage: baseline (--write|--check) PATH-TO-HARNESS".into());
    };
    let write = mode == "--write";
    if !write && mode != "--check" {
        return Err("expected --write or --check".into());
    }
    let file = PathBuf::from(format!(
        "docs/roadmap/v0.0.3/m2/evidence/baseline-{triple}.tsv"
    ));
    let stored = if write {
        None
    } else {
        let text = fs::read_to_string(&file).map_err(|e| {
            format!(
                "no readable baseline for {triple} at {}: {e}",
                file.display()
            )
        })?;
        Some(parse(&text)?)
    };
    let archive = std::path::absolute(archive)?;
    let profile = match archive
        .parent()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str())
    {
        Some("release") => "release",
        Some("debug") => "dev",
        _ => return Err("expected archive in Cargo debug or release directory".into()),
    };
    eprintln!("{triple} harness {profile}: {}", archive.display());
    let work_dir =
        env::current_dir()?.join(format!("target/baseline-{}", std::process::id()));
    let options = BuildOptions {
        triple: triple.into(),
        toolchain: LinkTools::from_machine().map_err(|e| format!("{e:?}"))?,
        archive,
        profile: ArchiveProfile::Harness,
        output: work_dir.join(format!("program{}", env::consts::EXE_SUFFIX)),
        work_dir,
    };
    fs::create_dir_all("target")?;
    fs::create_dir(&options.work_dir)?;
    let result = suite(&options, profile, stored, &file);
    fs::remove_dir_all(&options.work_dir)?;
    result
}

fn suite(
    options: &BuildOptions,
    profile: &str,
    stored: Option<Metrics>,
    file: &Path,
) -> Result<()> {
    let mut exact = Metrics::new();
    let mut recorded = String::new();
    for name in PROGRAMS {
        eprintln!("{name}");
        let (metrics, times) = measure(name, options, stored.is_none())
            .map_err(|e| format!("{name}: {e}"))?;
        exact.extend(
            metrics
                .into_iter()
                .map(|(key, value)| (format!("{name}\t{key}"), value)),
        );
        for (key, value) in times {
            recorded.push_str(&format!("# {name}\t{key}\t{value}\n"));
        }
    }
    if let Some(expected) = stored {
        return compare(&expected, &exact);
    }
    let mut text = metadata(&options.toolchain, profile)?;
    text.push_str(&recorded);
    for (key, value) in exact {
        text.push_str(&format!("{key}\t{value}\n"));
    }
    fs::write(file, text)?;
    Ok(())
}

fn main() -> ExitCode {
    match std::thread::Builder::new()
        .stack_size(vibra_conformance::parallel::WORKER_STACK_BYTES)
        .spawn(baseline)
    {
        Ok(worker) => worker.join().unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn baseline() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_differences_name_program_and_metric() -> Result<()> {
        let original = parse("fold\tcharged\t7\nfold\tcalls.add\t1\n")?;
        let changed = parse("fold\tcharged\t8\nfold\tcalls.sub\t1\n")?;
        let Err(diff) = compare(&original, &changed) else {
            return Err("accepted changed counts".into());
        };
        for key in ["fold\tcharged", "fold\tcalls.add", "fold\tcalls.sub"] {
            assert!(diff.to_string().contains(key));
        }
        assert!(parse("fold\tcharged\t1\nfold\tcharged\t1\n").is_err());
        assert!(parse("fold\tcharged\tbad\n").is_err());
        Ok(())
    }

    #[test]
    fn recording_does_not_enter_comparison() -> Result<()> {
        let samples =
            [50, 30, 5, 8, 3, 99, 10, 7, 55, 20, 18].map(Duration::from_micros);
        assert_eq!(median(samples), 18);
        compare(
            &parse("# fold\trunUs\t18\nfold\tcharged\t7\n")?,
            &parse("# fold\trunUs\t900\nfold\tcharged\t7\n")?,
        )
    }
}
