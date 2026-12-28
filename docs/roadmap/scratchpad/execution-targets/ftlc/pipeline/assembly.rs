// Append to crates/vibra-ir/tests/it/shape.rs in a disposable build copy.
#[test]
fn measure_assembly() {
    use std::time::Instant;
    let mut functions = vec![identity()];
    for n in 1..=511 {
        let mut body = int(n);
        for _ in 0..8 {
            body = call(0, vec![body]);
        }
        functions.push(function(
            &format!("f{n}"),
            signature(vec![], Type::I32),
            body,
            0,
        ));
    }
    let mut input = parts(vec![], functions);
    let old = CheckedModuleSet::try_new(input.clone()).unwrap();
    input.functions[511].body =
        vibra_ir::FunctionBody::Expr(Box::new(call(0, vec![int(42)])));
    let reference = CheckedModuleSet::try_new(input.clone()).unwrap();
    for block in 0..=51 {
        for i in 0..2 {
            let reuse = (i + block) % 2 == 0;
            let data = input.clone();
            let start = Instant::now();
            let result =
                CheckedModuleSet::reassemble(data, reuse.then_some(&old)).unwrap();
            let ns = start.elapsed().as_nanos();
            assert_eq!(result, reference);
            let arm = if reuse { "current" } else { "parent" };
            println!("assembly,{block},{arm},{ns}");
        }
    }
}
