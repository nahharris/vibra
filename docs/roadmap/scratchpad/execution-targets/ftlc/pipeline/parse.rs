//! rustc -O --edition 2024 with the release vibra_syntax rlib.
use std::{env, fs, hint::black_box, time::Instant};
use vibra_syntax::{parse_source, with_source_cache};

fn main() {
    let original = fs::read_to_string(env::args().nth(1).unwrap()).unwrap();
    let edit = original.replace("x 511u64", "x 510u64");
    assert_ne!(original, edit);
    let sources = [original.as_bytes(), edit.as_bytes()];
    let parse = |i: usize| parse_source(Some("main"), black_box(sources[i % 2]));
    let reference = [parse(0), parse(1)];
    assert!(reference.iter().all(|doc| doc.diagnostics().is_empty()));
    println!("case,block,arm,ns");
    for block in 0..=51 {
        for i in 0..2 {
            let shared = (i + block) % 2 == 0;
            let measure = || {
                let first = parse(0);
                let start = Instant::now();
                for turn in 1..=20 {
                    black_box(parse(turn));
                }
                let nanos = start.elapsed().as_nanos() / 20;
                let last = parse(1);
                assert_eq!(last.root(), reference[1].root());
                assert_eq!(last.text(), reference[1].text());
                assert_eq!(
                    std::ptr::eq(first.root().unwrap(), last.root().unwrap()),
                    shared
                );
                let arm = if shared { "current" } else { "parent" };
                println!("tree511,{block},{arm},{nanos}");
            };
            if shared {
                with_source_cache(measure);
            } else {
                measure();
            }
        }
    }
}
