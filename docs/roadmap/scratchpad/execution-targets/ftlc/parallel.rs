// Inserted only in the disposable copy of vibra-codegen/src/emit.rs.
// Translate serially so imports, operand lists and IDs retain their original order.
// Distribute independent Cranelift contexts, then commit in function order.
if workers > 0 {
    let isa = services.module.isa();
    let batch = pending.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        for chunk in pending.chunks_mut(batch) {
            scope.spawn(move || {
                for (_, ctx) in chunk {
                    ctx.compile(isa, &mut Default::default()).unwrap();
                }
            });
        }
    });
    for (id, ctx) in pending {
        let compiled = ctx.compiled_code().unwrap();
        let buf = &compiled.buffer;
        let relocs = buf.relocs().iter().map(|r| {
            cranelift_module::ModuleReloc::from_mach_reloc(r, &ctx.func, id)
        }).collect::<Vec<_>>();
        services.module.define_function_bytes(
            id, buf.alignment as u64, buf.data(), &relocs
        ).map_err(backend)?;
    }
}
