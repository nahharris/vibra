// Experiment for a single process, one compiler binary and fixed ISA settings.
// Preserve the serial order of all symbol declarations and function definitions.
if workers > 0 {
    type Entry = (Target, FuncId, cranelift_codegen::ir::Function,
        u64, Vec<u8>, Vec<cranelift_module::ModuleReloc>);
    thread_local! { static LAST: std::cell::RefCell<Vec<Entry>> = const { std::cell::RefCell::new(Vec::new()) }; }
    let reuse = crate::MEMO.load(std::sync::atomic::Ordering::Relaxed);
    let mut previous = if reuse { LAST.take() } else { Vec::new() }.into_iter();
    let translated = clock.elapsed().as_micros();
    let mut slots = Vec::new();
    let mut jobs = Vec::new();
    for (i, (id, ctx)) in pending.into_iter().enumerate() {
        if let Some(old) = previous.next()
            && old.0 == *target && old.1 == id && old.2 == ctx.func {
            slots.push(Some(old));
        } else {
            slots.push(None);
            let key = reuse.then(|| ctx.func.clone());
            jobs.push((i, id, key, ctx));
        }
    }
    let misses = jobs.len();
    let lookup = clock.elapsed().as_micros();
    let isa = services.module.isa();
    let batch = jobs.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        for chunk in jobs.chunks_mut(batch) {
            scope.spawn(move || {
                for (_, _, _, ctx) in chunk {
                    ctx.compile(isa, &mut Default::default()).unwrap();
                }
            });
        }
    });
    let compiled_at = clock.elapsed().as_micros();
    let mut todo = jobs.into_iter();
    let count = slots.len();
    let mut saved = Vec::new();
    for (i, slot) in slots.into_iter().enumerate() {
        if let Some(old) = slot {
            services.module.define_function_bytes(old.1, old.3, &old.4, &old.5).map_err(backend)?;
            saved.push(old);
        } else {
            let (index, id, key, ctx) = todo.next().unwrap();
            assert_eq!(i, index);
            let buf = &ctx.compiled_code().unwrap().buffer;
            let relocs = buf.relocs().iter().map(|r| {
                cranelift_module::ModuleReloc::from_mach_reloc(r, &ctx.func, id)
            }).collect::<Vec<_>>();
            let alignment = buf.alignment as u64;
            services.module.define_function_bytes(id, alignment, buf.data(), &relocs).map_err(backend)?;
            if let Some(key) = key {
                saved.push((*target, id, key, alignment, buf.data().to_vec(), relocs));
            }
        }
    }
    if reuse { LAST.set(saved); }
    crate::BACK.set([translated, lookup-translated, compiled_at-lookup,
        clock.elapsed().as_micros()-compiled_at, count as u128, misses as u128]);
}
