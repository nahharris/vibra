// Appended to a copy of the M2 baseline's preparation and correctness helpers.
fn main() -> Result<()> {
    let args = env::args().collect::<Vec<_>>();
    let work_dir = env::current_dir()?.join("target/ftlc-probe");
    let mut options = BuildOptions {
        triple: native_target().unwrap().triple().into(),
        toolchain: LinkTools::from_machine().unwrap(),
        archive: std::path::absolute(&args[1])?,
        profile: ArchiveProfile::Harness,
        output: work_dir.join("test.exe"),
        work_dir,
    };
    let LinkTools::Msvc(ms) = &options.toolchain else { panic!("Windows only") };
    eprintln!("MSVC {} / SDK {}", ms.msvc_version, ms.sdk_version);
    let original = ms.link.clone();
    if args[3] == "fresh" {
        let start = Instant::now();
        let prepared = prepare(&args[4])?;
        let a = Instant::now();
        let built = build_target(&prepared, &options).unwrap();
        let end = Instant::now();
        println!("{},{}", (a-start).as_micros(), (end-start).as_micros());
        let (expected, _) = reference(&prepared)?;
        execute(&built.executable, &expected)?;
        return Ok(());
    }
    let mut seed = 3751u64;
    println!("case,round,workers,linker,prepare_us,lower_us,verify_us,metadata_us,emit_us,object_us,link_us,total_us,obj_bytes,exe_bytes");
    for name in &args[4..] {
        let (expected, _) = reference(&prepare(name)?)?;
        let mut control = None;
        let mut counters = None;
        for round in 0..=args[3].parse::<usize>()? {
            let mut arms = [(0, "msvc"), (6, "msvc"), (0, "lld"), (6, "lld")];
            if round > 0 {
                for i in (1..arms.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    arms.swap(i, (seed >> 32) as usize % (i + 1));
                }
            }
            for (workers, linker) in arms {
                let LinkTools::Msvc(ms) = &mut options.toolchain else { unreachable!() };
                ms.link = if linker == "msvc" { original.clone() } else { args[2].clone().into() };
                vibra_build::WORKERS.store(workers, std::sync::atomic::Ordering::Relaxed);
                let start = Instant::now();
                let prepared = prepare(name)?;
                let a = Instant::now();
                let obj = vibra_build::build_object(&prepared, &options.triple).unwrap();
                let b = Instant::now();
                let built = vibra_build::link_object(&prepared.plan().target, &obj, &options).unwrap();
                let end = Instant::now();
                let [lower, verify, metadata, emit] = vibra_build::TIMES.get();
                assert_eq!(control.get_or_insert_with(|| obj.as_bytes().to_vec()).as_slice(), obj.as_bytes());
                let observed = execute(&built.executable, &expected)?;
                assert_eq!(&*counters.get_or_insert_with(|| observed.clone()), &observed);
                println!("{name},{round},{workers},{linker},{},{lower},{verify},{metadata},{emit},{},{},{},{},{}",
                    (a-start).as_micros(), (b-a).as_micros(), (end-b).as_micros(), (end-start).as_micros(),
                    obj.as_bytes().len(), fs::metadata(&built.executable)?.len());
            }
        }
    }
    Ok(())
}
