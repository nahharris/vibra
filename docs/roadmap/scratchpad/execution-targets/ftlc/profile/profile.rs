    use std::sync::atomic::Ordering::Relaxed;
    use sha2::{Digest, Sha256};
    use vibra_diagnostics::{mark, MARKS};
    let name = &args[2];
    let rounds: usize = args[3].parse()?;
    let edit = rounds > 0;
    assert!(!edit || name == "tree511");
    let path = Path::new("examples/m2-baseline/tree511/src/app/main.vib");
    let text = fs::read_to_string(path)?;
    let changed = text.replace("x 511u64", "x 512u64");
    assert_ne!(text, changed);
    vibra_syntax::REUSE.store(true, Relaxed);
    vibra_build::WORKERS.store(if name == "start" {0} else {6}, Relaxed);
    let mut seed = 79u64;
    for n in 0..=rounds {
        let mut arms = if edit {
            if n == 0 { vec!["seed"] } else { vec!["full", "memo"] }
        } else { vec!["fresh", "warm"] };
        if edit {
            fs::write(path, if n % 2 == 1 { &changed } else { &text })?;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            if seed >> 63 != 0 { arms.reverse(); }
        }
        let mut control = None;
        for arm in arms {
            vibra_build::MEMO.store(arm == "memo" || arm == "seed", Relaxed);
            MARKS.with_borrow_mut(|v| v.clear());
            mark("start");
            let t = Instant::now();
            let prepared = prepare(name)?;
            let a = Instant::now();
            mark("prepare_tail");
            let obj = vibra_build::build_object(&prepared, &options.triple).unwrap();
            let b = Instant::now();
            mark("object");
            let built = vibra_build::link_object(&prepared.plan().target, &obj, &options).unwrap();
            let end = Instant::now();
            mark("linker");
            let mut row = BTreeMap::new();
            MARKS.with_borrow(|v| {
                let mut lib = false;
                for pair in v.windows(2) {
                    let (key, stamp) = pair[1];
                    let prefix = if lib { "std_" } else { "" };
                    let tag = format!("{prefix}{key}");
                    assert!(row.insert(tag, (stamp-pair[0].1).as_micros()).is_none());
                    if key == "before_library" { lib = true; }
                    if key == "library_end" { lib = false; }
                }
            });
            let [lower, verify, metadata, emit] = vibra_build::TIMES.get();
            let [translate, lookup, backend, define, functions, misses] = vibra_build::BACK.get();
            for (key, value) in [
                ("prepare", (a-t).as_micros()), ("link", (end-b).as_micros()),
                ("total", (end-t).as_micros()), ("lower",lower), ("verify",verify),
                ("metadata",metadata), ("emit",emit), ("translate",translate),
                ("lookup",lookup), ("backend",backend), ("define",define),
                ("functions",functions), ("misses",misses),
                ("object_bytes", obj.as_bytes().len() as u128)
            ] { row.insert(key.to_string(), value); }
            EXPECTED.store((n%2) as u8, Relaxed);
            let (doc, _) = reference(&prepared)?;
            let native = execute(&built.executable, &doc)?;
            if let Some(lld) = args.get(4) {
                let mut cmd = built.command.clone();
                cmd.program = lld.into();
                cmd.args.push("/time".into());
                cmd.args.push("/Brepro".into());
                fs::remove_file(&options.output)?;
                let link_start = Instant::now();
                let report = vibra_build::run_link(&cmd, &vibra_build::link_environment(&options.work_dir)).unwrap();
                let wall = link_start.elapsed().as_micros();
                let exe = format!("{:x}", Sha256::digest(fs::read(&options.output)?));
                assert_eq!(native, execute(&options.output, &doc)?);
                eprintln!("{}", serde_json::json!({"arm":arm,"lld_us":wall,"report":report,"image":exe}));
            }
            let digest = format!("{:x}", Sha256::digest(obj.as_bytes()));
            let obs = (obj, doc, native);
            if let Some(prior) = &control { assert_eq!(&obs,prior); } else { control = Some(obs); }
            println!("{}",serde_json::json!({"case":name,"round":n,"arm":arm,
                "object_sha256":digest,"exit":n%2,"metrics":row}));
        }
    }
    if edit { fs::write(path,text)?; }
    Ok(())
}

static EXPECTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
