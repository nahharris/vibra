//! Offline keyword inventory. Link against the active language lexer.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::Command;
use vibra_syntax::{RESERVED_WORDS, TokenKind, lex};

const CANDIDATES: &[&str] = &[
    "when",
    "invariant",
    "def",
    "enddef",
    "elseif",
    "otherwise",
    "lambda",
    "endlambda",
    "procLambda",
    "endprocLambda",
    "endcase",
    "enum",
    "variant",
    "generic",
    "block",
    "endblock",
    "associated",
    "chooseType",
    "abstract",
    "endrequires",
    "endensures",
    "endinvariant",
    "endwhere",
];

fn names(text: &str) -> Vec<&str> {
    lex(text)
        .tokens
        .into_iter()
        .filter(|t| t.kind == TokenKind::Identifier)
        .map(|t| &text[t.span.start()..t.span.end()])
        .collect()
}

fn main() {
    assert_eq!(
        names("let when be @a.when endlet // def\n\"invariant\""),
        ["when"]
    );
    assert_eq!(names("{invariant: 1 def: 2}"), ["invariant", "def"]);
    assert_eq!(names("let when2 be x.def endlet"), ["when2", "x", "def"]);
    let files = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--",
            "*.vib",
            "*.vibon",
            ":!archive",
            ":!docs",
        ])
        .output()
        .unwrap();
    assert!(files.status.success());
    let mut counts = BTreeMap::new();
    let mut vocabulary = BTreeSet::new();
    let mut hits = BTreeMap::new();
    let mut variant_fields = 0;
    for path in std::str::from_utf8(&files.stdout)
        .unwrap()
        .split_terminator('\0')
    {
        let extension = path.rsplit_once('.').unwrap().1;
        let counter = counts.entry(extension).or_insert([0usize; 3]);
        counter[0] += 1;
        let bytes = fs::read(path).unwrap();
        let Ok(text) = std::str::from_utf8(&bytes) else {
            println!("Non-UTF8 input: {path}");
            counter[1] += 1;
            continue;
        };
        if extension == "vibon" && text.contains("variant") {
            let tokens: Vec<_> = lex(text)
                .tokens
                .into_iter()
                .filter(|t| !t.kind.is_trivia())
                .collect();
            variant_fields += tokens
                .windows(2)
                .filter(|w| {
                    w[0].kind == TokenKind::Identifier
                        && &text[w[0].span.start()..w[0].span.end()] == "variant"
                        && w[1].kind == TokenKind::Colon
                })
                .count();
        }
        for word in names(text) {
            counter[2] += 1;
            vocabulary.insert(word.to_string());
            if CANDIDATES.contains(&word) {
                let hit = hits.entry(word.to_string()).or_insert((0, BTreeSet::new()));
                hit.0 += 1;
                hit.1.insert(path);
            }
        }
    }
    println!("VIBON variant followed by colon: {variant_fields}");
    println!("Reserved today: {}", RESERVED_WORDS.len());
    println!("File count, skipped non-UTF8, identifier tokens: {counts:?}");
    println!("Distinct identifier spellings: {}", vocabulary.len());
    for &word in CANDIDATES {
        assert!(!RESERVED_WORDS.contains(&word));
        let (n, paths) = hits.remove(word).unwrap_or_default();
        println!("{word}: {n} tokens in {} files", paths.len());
        for path in paths.iter().take(3) {
            println!("  {path}");
        }
    }
}
