//! Release probe for the emission boundary on grant-free fixtures.
use std::{fs, path::Path, time::Instant};
use vibra_codegen::{Inputs, Object, Target, emit, with_function_cache};
use vibra_exec::{Program, verified};
use vibra_host::launch::LaunchInputs;
use vibra_host::launch_data::{LaunchRecord, encode, encode_origins, origins_digest};
use vibra_lower::lower_with_leaves;
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, run::prepare_target};

fn prepare(dir: &Path, text: &str) -> (Program, Inputs) {
    fs::write(dir.join("src/app/main.vib"), text).unwrap();
    let capture = WorkspaceCapture::capture(dir, Discovery::Search);
    let snap = capture.snapshot().unwrap();
    assert!(capture.diagnostics().is_empty());
    let p = prepare_target(snap, None, &Expectations::default()).unwrap();
    assert!(p.shape.leaves.is_empty());
    let program = lower_with_leaves(&p.program, &[]).unwrap();
    let record = LaunchRecord::from_inputs(
        &LaunchInputs {
            plan: p.plan(),
            shape: &p.shape,
            ceiling: &p.ceiling(),
            header: p.header.clone(),
        },
        p.target_origin.clone(),
    )
    .unwrap();
    assert!(p.plan().startup_operations().into_iter().next().is_none());
    assert!(program.host_symbols().is_empty());
    let origins = encode_origins(&program.origins).into_bytes();
    let inputs = Inputs {
        registry_minor: program.registry_minor(),
        symbols: Vec::new(),
        launch_record: encode(&record).into_bytes(),
        origins_digest: origins_digest(&origins),
        origins,
    };
    (program, inputs)
}

fn measure((program, inputs): &(Program, Inputs)) -> (Object, u128) {
    let proof = verified(program).unwrap();
    let start = Instant::now();
    let obj = emit(proof, &Target::WINDOWS_X64, inputs).unwrap();
    (obj, start.elapsed().as_nanos())
}

fn run(root: &Path, scratch: &Path, case: &str) {
    let src = root.join(case);
    let dir = scratch.join(case);
    fs::create_dir_all(dir.join("src/app")).unwrap();
    fs::copy(src.join("project.vibon"), dir.join("project.vibon")).unwrap();
    let text = fs::read_to_string(src.join("src/app/main.vib")).unwrap();
    let edit = if case == "start" {
        text.replace("0u8", "1u8")
    } else {
        text.replace("x 511u64", "x 510u64")
    };
    assert_ne!(text, edit);
    let versions = [prepare(&dir, &text), prepare(&dir, &edit)];
    let count = versions[0].0.functions.len();
    let clean = versions.each_ref().map(|v| measure(v).0);
    assert_ne!(clean[0], clean[1]);
    for block in 0..=16 {
        let i = block % 2;
        let order = if block % 4 < 2 {
            ["full", "edit", "fill"]
        } else {
            ["fill", "edit", "full"]
        };
        for arm in order {
            let (obj, ns) = match arm {
                "full" => measure(&versions[i]),
                "edit" => with_function_cache(|| {
                    let (seed, _) = measure(&versions[1 - i]);
                    assert_eq!(seed, clean[1 - i]);
                    measure(&versions[i])
                }),
                "fill" => with_function_cache(|| measure(&versions[i])),
                _ => unreachable!(),
            };
            assert_eq!(obj, clean[i]);
            println!(
                "{case},{block},{i},{arm},{count},{},{ns}",
                obj.as_bytes().len()
            );
        }
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    std::thread::Builder::new()
        .stack_size(vibra_workspace::COMMAND_STACK)
        .spawn(move || {
            let scratch = Path::new(&args[2]);
            fs::create_dir(scratch).unwrap();
            println!("case,block,version,arm,functions,bytes,emit_ns");
            for case in ["start", "tree511"] {
                run(Path::new(&args[1]), scratch, case);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
