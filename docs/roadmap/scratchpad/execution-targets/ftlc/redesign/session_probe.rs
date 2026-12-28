//! Standalone measurement of prepared-target reuse on two fixed, grant-free fixtures.
//! Takes generated examples directory and a fresh scratch directory, in that order.
use std::{fs, path::Path, time::Instant};
use vibra_host::system::{SystemDriver, SystemInputs};
use vibra_workspace::{
    Discovery, Expectations, MemoryBudget, WorkspaceCapture,
    run::{PreparedTarget, prepare_target},
    with_source_cache,
};

fn execute(p: &PreparedTarget) -> (String, u8) {
    let result = p.run_with(
        &mut SystemDriver::new(SystemInputs::process(vec![])),
        &mut p.interpreter(MemoryBudget::DEFAULT),
        |_| (vec![], vec![]),
    );
    (result.document(), result.application_code.unwrap())
}
fn run(root: &Path, dir: &Path, case: &str) {
    let src = root.join(case);
    let dst = dir.join(case);
    fs::create_dir(&dst).unwrap();
    fs::create_dir_all(dst.join("src/app")).unwrap();
    fs::copy(src.join("project.vibon"), dst.join("project.vibon")).unwrap();
    let input = fs::read_to_string(src.join("src/app/main.vib")).unwrap();
    let edited = if case == "start" {
        input.replace("0u8", "1u8")
    } else {
        input.replace("x 511u64", "x 510u64")
    };
    assert_ne!(input, edited);
    let mut cached = None;
    for block in 0..12 {
        let choice = block % 2;
        let path = dst.join("src/app/main.vib");
        fs::write(&path, if choice == 0 { &input } else { &edited }).unwrap();
        let mut reference = None;
        for phase in if block % 4 < 2 {
            ["edit", "hit", "full"]
        } else {
            ["edit", "full", "hit"]
        } {
            let start = Instant::now();
            let (captured, prepared, executed, result) = with_source_cache(|| {
                let capture = WorkspaceCapture::capture(&dst, Discovery::Search);
                let snap = capture.snapshot().unwrap();
                assert!(
                    capture.diagnostics().is_empty()
                        && snap.limit_faults().is_empty()
                        && snap.unavailable().is_empty()
                );
                let key = snap.revision_records();
                let captured = start.elapsed().as_nanos();
                let same = cached.as_ref().is_some_and(|(prev, _)| prev == &key);
                assert_eq!(same, phase != "edit");
                if !same || phase == "full" {
                    let p =
                        prepare_target(snap, None, &Expectations::default()).unwrap();
                    cached = Some((key, p));
                }
                let p = &cached.as_ref().unwrap().1;
                let prepared = start.elapsed().as_nanos();
                let result = execute(p);
                let executed = start.elapsed().as_nanos();
                (captured, prepared, executed, result)
            });
            let total = start.elapsed().as_nanos();
            assert_eq!(result.1, choice as u8);
            assert_eq!(&result, reference.get_or_insert(result.clone()));
            println!(
                "{case},{block},{phase},{captured},{},{},{total},{}",
                prepared - captured,
                executed - prepared,
                result.1
            );
        }
        if block == 5 {
            fs::write(&path, input.replace("ExitCode(0u8)", "ExitCode(false)"))
                .unwrap();
            let c = WorkspaceCapture::capture(&dst, Discovery::Search);
            let s = c.snapshot().unwrap();
            assert_ne!(s.revision_records(), cached.as_ref().unwrap().0);
            let failed = prepare_target(s, None, &Expectations::default()).unwrap_err();
            assert!(
                failed
                    .diagnostics
                    .iter()
                    .any(|d| d.code().as_atom() == "@type.argumentMismatch")
            );
        }
    }
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    std::thread::Builder::new()
        .stack_size(vibra_workspace::COMMAND_STACK)
        .spawn(move || {
            let dir = Path::new(&args[2]);
            fs::create_dir(dir).unwrap();
            println!("case,block,phase,capture_ns,prepare_ns,execute_ns,total_ns,exit");
            for case in ["start", "tree511"] {
                run(Path::new(&args[1]), dir, case);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
