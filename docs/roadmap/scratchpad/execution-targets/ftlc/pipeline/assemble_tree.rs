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
            .module_set()
            .clone()
    };
    let a = get(&text);
    let b = get(&text.replace("x 511u64", "x 510u64"));
    assert_ne!(a, b);
    eprintln!(
        "{} functions, {} closures, {} changed functions",
        a.functions().len(),
        a.flow().closures.len(),
        a.functions()
            .iter()
            .zip(b.functions())
            .filter(|(x, y)| x != y)
            .count()
    );
    println!("case,block,arm,ns");
    for block in 0..=51 {
        for i in 0..2 {
            let reuse = (block + i) % 2 == 0;
            let (old, new) = if block % 2 == 0 { (&a, &b) } else { (&b, &a) };
            let parts = vibra_ir::ModuleSetParts {
                library: new.library().clone(),
                types: new.types().types().values().cloned().collect(),
                interfaces: new.interfaces().values().cloned().collect(),
                globals: new.globals().to_vec(),
                functions: new.functions().to_vec(),
                implementations: new.implementations().to_vec(),
            };
            let start = std::time::Instant::now();
            let result = vibra_ir::CheckedModuleSet::reassemble(
                parts,
                reuse.then_some(old.as_ref()),
            )
            .unwrap();
            let ns = start.elapsed().as_nanos();
            assert_eq!(&result, new);
            let arm = if reuse { "current" } else { "parent" };
            println!("tree511,{block},{arm},{ns}");
        }
    }
}
