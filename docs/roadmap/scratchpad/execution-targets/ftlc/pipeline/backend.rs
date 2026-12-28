use std::{fs, path::Path};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, run::prepare_target};
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let root = Path::new(&args[2]);
    fs::create_dir(root).unwrap();
    fs::create_dir_all(root.join("src/app")).unwrap();
    let tree = Path::new(&args[1]);
    fs::copy(tree.join("project.vibon"), root.join("project.vibon")).unwrap();
    let text = fs::read_to_string(tree.join("src/app/main.vib")).unwrap();
    let get = |s: &str| {
        fs::write(root.join("src/app/main.vib"), s).unwrap();
        let capture = WorkspaceCapture::capture(root, Discovery::Search);
        prepare_target(capture.snapshot().unwrap(), None, &Expectations::default())
            .unwrap()
            .program
    };
    let n = args[3].to_str().unwrap();
    let changed = text.replace(
        &format!("x {n}u64"),
        &format!("x {}u64", n.parse::<usize>().unwrap() - 1),
    );
    assert_ne!(text, changed);
    let programs = [get(&text), get(&changed)]
        .map(|checked| vibra_lower::lower(&checked).unwrap());
    let target = vibra_codegen::Target::WINDOWS_X64;
    let inputs = programs.each_ref().map(|p| {
        let origins = vibra_host::launch_data::encode_origins(&p.origins).into_bytes();
        vibra_codegen::Inputs {
            registry_minor: p.registry_minor(),
            symbols: p.host_symbols().into_iter().collect(),
            launch_record: b"probe".to_vec(),
            origins_digest: vibra_host::launch_data::origins_digest(&origins),
            origins,
        }
    });
    let proof = programs
        .each_ref()
        .map(|p| vibra_exec::verified(p).unwrap());
    for i in 0..2 {
        fs::write(
            root.join(format!("{i}.obj")),
            vibra_codegen::emit(proof[i], &target, &inputs[i])
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
    }
    println!("ready");
    vibra_codegen::with_function_cache(|| {
        for line in std::io::stdin().lines() {
            let i = line.unwrap().parse::<usize>().unwrap() % 2;
            let start = std::time::Instant::now();
            let valid = vibra_exec::verified(&programs[i]).unwrap();
            let verify = start.elapsed().as_nanos();
            let start = std::time::Instant::now();
            let object = vibra_codegen::emit(valid, &target, &inputs[i]).unwrap();
            let emit = start.elapsed().as_nanos();
            assert_eq!(
                object.as_bytes(),
                fs::read(root.join(format!("{i}.obj"))).unwrap()
            );
            println!("{verify},{emit}");
        }
    });
}
