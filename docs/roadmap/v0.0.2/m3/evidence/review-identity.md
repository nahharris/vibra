# Review of identity, approvals, and the pin

This document is the evidence of [step 23](../steps/23-review-identity.md).
It is an adversarial review of the code that hashes a declaration, a claim,
a witness, and a workspace revision, that reads and states an approval, that
decides the pin a caller gives with `--expect-approval`, and that builds the
pinned set. The review reads that code against
[05 Tooling](../../../../spec/05-tooling.md),
[02 Type system](../../../../spec/02-type-system.md#declared-types), the
decided answers of the [questions](../spec-questions.md), and rows I1 to I4,
I12 to I14, I20, I21, I26, and I27 of the
[architecture](../architecture.md), section 2. It looks for a program, a
document, or a sequence of commands under which an identity, an approval,
the pin, or the pinned set behaves other than those texts say. It changes no
code.

## 1. Reviewer, machine, and commit

| | |
| --- | --- |
| Reviewing model | `claude-fable-5-2` |
| Commit reviewed | `149cdb21` (`149cdb21e48ae2cdf59daad50980d2b93ac018c4`) |
| Tool | `target\debug\vibra.exe` built from that commit by `cargo build --locked --offline -p vibra-cli`, `toolVersion` `0.0.1` |
| Machine | Windows 11 Home Single Language, build 10.0.26300; 22 logical processors; between 14 and 15 GB of memory free while the probes ran |
| Probe trees | Under `%TEMP%\vibra-ri23` on the NTFS volume `C:`; none inside the repository |
| Links | A hard link, a junction, and a file symbolic link are each created without elevation |
| Shell | PowerShell 7; every command line below is the tool's own, with `--format json --workspace TREE` before the command |
| Not available at this commit | `edit rename`, `edit imports`, `lint`, and `project init` answer unavailable; identities are read with `query SUBJECT --expand declarations` and from the `postconditions` of a plan |

The review ran 122 probes and has 14 findings: 2 blockers, 3 major, and 9
minor.

## 2. Findings

A finding is a behaviour a probe reproduces and a sentence of a chapter or
of a decided answer contradicts. Its class says what is wrong: `identity`
(a hash is equal where the texts say it differs, or differs where they say
it is equal, or exists where it must not), `approval` (an approval's state,
its causes, or a `voids` list is wrong), `pin` (the decision of
`--expect-approval` is not made, or not made first), `presentation` (what a
command prints is not what it decided), `case` (a conformance expectation a
chapter contradicts), or `specification` (the chapters are silent or
disagree on something a probe observes; the review quotes both and does not
decide). The step guide names four grades of severity; this review uses
three, as the other reviews of this milestone do. A finding is a `blocker`
when an approval is in force over something it does not cover, a command
runs or writes under a pin that does not hold, or two different programs
have one identity that the chapters say tells them apart; `major` when an
identity, a state, a cause, or a `voids` list is wrong in a way a repair
loop or an approver would act on; and `minor` for anything else a user can
observe.

| Finding | Class | Severity | Title |
| --- | --- | --- | --- |
| [RI-01](#ri-01) | `identity` | blocker | An implementation written in an interface for a builtin type is in no claim |
| [RI-02](#ri-02) | `identity` | blocker | Beside a capture fault the envelope states one revision for different trees, and no approval |
| [RI-03](#ri-03) | `presentation` | major | A refusal of the pin answers `@command.trap` in JSON when a related document has no text in the response |
| [RI-04](#ri-04) | `pin` | major | An `edit` preview does not decide the pin |
| [RI-05](#ri-05) | `approval` | major | Beside a capture fault `fmt --write` changes a pinned module and states `voids: []` |
| [RI-06](#ri-06) | `pin` | minor | Beside a capture fault `check`, `test`, `run`, and `approve` answer the fault before the pin; `fmt` answers the pin |
| [RI-07](#ri-07) | `approval` | minor | The envelope of an `edit` states less than the edit's own check decided |
| [RI-08](#ri-08) | `specification` | minor | Whether the pin is decided before the expected revision and before a syntax rejection |
| [RI-09](#ri-09) | `specification` | minor | An approval document whose bytes are not canonical |
| [RI-10](#ri-10) | `specification` | minor | The order of a type's fields and cases is in no claim |
| [RI-11](#ri-11) | `specification` | minor | A member's labelled default and the owner's claim |
| [RI-12](#ri-12) | `specification` | minor | A module has no claim and no witness, and an `impl` block has no record a query states |
| [RI-13](#ri-13) | `specification` | minor | A claim that exists beside a body error cannot be read from a query |
| [RI-14](#ri-14) | `specification` | minor | An ill-formed digest given to `--expect-approval` or `--expect-revision` |

## 3. Probes

Every probe ran on a tree under the probe directory. `base` is a copy of
[`examples/gate`](../../../../../examples/gate) after
`approve @gate --write`; its approval is `D`,
`sha256:586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87`,
equal to the SHA-256 of `approvals/gate.vibon`. `BAD` is `sha256:` and 64
zeros. A probe of two spellings writes two one-module library projects and
compares the `claimIdentity` and `witnessIdentity` of each declaration as
`query @workspace --expand declarations` states them. The answer `holds`
means the tool did what the chapters say, `fails` that it did not and a
finding follows, and `not run` that the probe could not be run here, with
the reason.

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 1 | `return "a"` against `return "\u{61}"` in a body: claim equal, witness differs, the caller's witness differs | holds | |
| 2 | `be "a"` against `be "\u{61}"` in a labelled default: claim differs | holds | |
| 3 | `return 1` against `return 1i32`: claim equal, witness differs | holds | |
| 4 | `be 2` against `be 2i32` in a labelled default: claim differs, the default's text is the field | holds | |
| 5 | `0x10i32` and `1_000i32`: each is `@syntax.invalidNumericLiteral`, so an integer has no second spelling of this kind | holds | |
| 6 | `1.0f64` against `1.00f64`: claim equal, witness differs | holds | |
| 7 | A doc string's indentation with equal processed text: claim equal, witness differs | holds | |
| 8 | A doc string's text: claim equal, witness differs | holds | |
| 9 | CRLF against LF inside a doc string: claim equal, witness differs | holds | |
| 10 | A comment, another layout, and CRLF between tokens: claim and witness equal, revision differs | holds | |
| 11 | The order of `given` entries: claim equal, witness differs | holds | |
| 12 | The order of the header's type parameters: claim differs | holds | |
| 13 | The order of two `impl` blocks in a type: claim equal, witness differs | holds | |
| 14 | `takes {}` and `performs {}` against the omitted sections: claim and witness equal | holds | |
| 15 | `representation @public` equal to the visibility against the omitted section: claim equal, witness differs | holds | |
| 16 | `representation @private` on a public type: claim differs | holds | |
| 17 | `visibility @private` against the omitted section: claim equal, witness differs | holds | |
| 18 | A result renamed: claim equal, witness differs | holds | |
| 19 | A positional parameter renamed: claim equal, witness differs | holds | |
| 20 | A bound changed (`Equatable` to `Ordered`): claim differs | holds | |
| 21 | A representation changed (`of I32` to `of I64`): claim differs | holds | |
| 22 | A guard's predicate and a guard's consequence changed: the declaration's claim differs | holds | |
| 23 | A type renamed: a new identity, and the claim and witness of the function whose signature names it differ; unrelated declarations keep both | holds | |
| 24 | A function moved to another module: a new identity, the caller's witness differs and its claim does not | holds | |
| 25 | `"é"` against `"e\u{301}"`: claim equal, witness differs | holds | |
| 26 | The fields of a declared record reordered: claim equal, witness differs | fails | [RI-10](#ri-10) |
| 27 | Two cases of a type exchanged: the type's claim and each case's claim equal, the type's witness differs | fails | [RI-10](#ri-10) |
| 28 | A member's body edited: the member's, the owner's, and a caller's witness differ, no claim differs | holds | |
| 29 | A member's access changed: the owner's claim differs | holds | |
| 30 | A member's labelled default changed: the member's claim differs, the owner's claim is equal | fails | [RI-11](#ri-11) |
| 31 | A member's guard changed: the member's claim differs, so the change is not witness-only | holds | |
| 32 | A case added to a type: the owner's claim differs, the other case's is equal | holds | |
| 33 | A `fn` member added to a type: the owner's claim differs, the other member's is equal | holds | |
| 34 | An abstract member added to an interface: the interface's claim differs | holds | |
| 35 | An associated type added to an interface: the interface's claim differs | holds | |
| 36 | A default member added to an interface: the interface's claim differs | holds | |
| 37 | The associated type an `impl` of a type chooses (`Item of U8` to `U16`): the type's claim differs | holds | |
| 38 | An `impl shapes.Display` added to a type through a qualified path: the type's claim differs | holds | |
| 39 | An `impl I32`, and an `impl List(I32)`, added to an interface: the interface's claim is equal | fails | [RI-01](#ri-01) |
| 40 | The associated type an `impl` written in an interface chooses, for nine receivers: the claim is equal for `I32`, `U8`, `Char`, `F64`, `List(I32)` and differs for `Bool`, `Str`, `Bytes`, `Option(I32)` | fails | [RI-01](#ri-01) |
| 41 | The plan of that change for `impl I32`: one `@witness` postcondition and no `@claim` | fails | [RI-01](#ri-01) |
| 42 | An `impl {I32 I32}` in an interface: `@name.wrongEntityKind`, and the interface has no claim | holds | |
| 43 | The body of the implementation member a caller selects: the caller's and its caller's witness differ, an unrelated function keeps its witness | holds | |
| 44 | The body of a default member a caller reaches at `I32`: the caller's witness differs | holds | |
| 45 | The body of the implementation a bound relies on: the generic function's and the applying function's witness differ | holds | |
| 46 | A body three modules away: the witness of each function on the path differs, no claim differs, an unrelated function keeps both | holds | |
| 47 | Two modules exchange their contents under an unchanged caller: the caller's witness differs | holds | |
| 48 | Two imports exchange their local names over declarations of equal text: the caller's witness differs | holds | |
| 49 | A body of the `@path` dependency of `base`: 11 of 28 witnesses of the program differ, the entry's among them, and no claim | holds | |
| 50 | A change of `@std` text, by a temporary test (below): the witness of every dependent differs | holds | |
| 51 | A binding's policy changed in `project.vibon`: the entry's claim differs, its witness is equal, and no other identity differs | holds | |
| 52 | The record of a module and of an `impl` block in `--expand declarations`: a module has `facts: null`, and no `impl` block is listed | fails | [RI-12](#ri-12) |
| 53 | `base` copied to a directory with a space in its name: same revision, the pin `D` admitted | holds | |
| 54 | `base` copied to a directory with a non-ASCII name: same revision, the same 28 pairs of identities, `check` and `test` admitted under `D` | holds | |
| 55 | `base` under another drive letter (`subst V:`): same revision, the same 28 pairs of identities, `check` and `test` admitted under `D` | holds | |
| 56 | A module file named `módulo.vib` or `my mod.vib`: `@module.invalidSegment` | holds | |
| 57 | Fifteen environment variables set (`NO_COLOR`, `CLICOLOR_FORCE`, `FORCE_COLOR`, `TERM`, `COLUMNS`, `LINES`, `LANG`, `LC_ALL`, `TZ`, `VIBRA_FORMAT`, `VIBRA_LOG`, `RUST_BACKTRACE`, `SOURCE_DATE_EPOCH`, `HOME`, `USERPROFILE`): the bytes of `check` in both formats, of `approve @gate`, and of a query are equal; `vibra-cli` and `vibra-workspace` read no environment variable | holds | |
| 58 | The declaration, claim, witness, and revision vectors recomputed outside the engine ([section 4](#4-the-vectors)) | holds | |
| 59 | The claim of `fn title` of `examples/gate` built by hand and compared with the tool ([section 4](#4-the-vectors)) | holds | |
| 60 | A sound declaration beside a type error in another body: it keeps both identities, equal to those of the tree with the error repaired | holds | |
| 61 | The declaration whose body has the type error: its claim exists (a plan that changes its access states `@claim` with both sides decided), its witness is `@unavailable`; the query states `facts: null` | fails | [RI-13](#ri-13) |
| 62 | A caller of that declaration, and a caller of the caller: each claim exists, each witness is `@unavailable` | holds | |
| 63 | A labelled default of the wrong type in a header: the declaration has no claim | holds | |
| 64 | A type whose representation is ill-formed (`of Option`), and a function whose signature names it: neither has a claim | holds | |
| 65 | A repeated root (`performs {StdoutText StdoutText}`, `@effect.duplicateRoot`): the procedure keeps both identities, its claim equal to the one without the repeat | holds | |
| 66 | A test module with no import of `@std.assert` (`@module.missingRequiredImport`): its declarations keep both identities | holds | |
| 67 | A call that refutes a bare `requires` (`@contract.refuted`): the caller, the callee, and a caller above keep both identities | holds | |
| 68 | A member whose body, or whose header, has a type error: the sibling member keeps both identities | holds | |
| 69 | A guard that is not a `Bool` (`@contract.invalidPredicate`): the declaration has no claim | holds | |
| 70 | An approval whose entry has no claim (an unknown type, or an ill-typed default, in the entry's header): `@stale` with cause `@claim`, under the pin `@project.staleApproval` | holds | |
| 71 | `approve @gate` beside an error: exit 1 with the check's diagnostics; the presentation is printed when the entry has a claim and the payload is `{}` when it has none; `--write` writes nothing | holds | |
| 72 | A comment appended to `tests/main.vib`: `@stale`, cause `@file` | holds | |
| 73 | A fixture constant of `tests/main.vib` changed: `@stale`, `check` and `test` refused under `D` | holds | |
| 74 | A helper module no test names added to `tests/`: `@stale`, cause `@file` `tests/helper.vib` | holds | |
| 75 | A body of a module of the `@path` dependency: `@stale`, cause `@file` | holds | |
| 76 | A module added to the dependency: `@stale`, cause `@file` | holds | |
| 77 | A newline appended to `project.vibon`: `@stale`, cause `@file` | holds | |
| 78 | A newline appended to the dependency's `project.vibon`: `@stale`, cause `@file` | holds | |
| 79 | A comment in a module of the approved target: `@current`, the pin admitted | holds | |
| 80 | The entry's `visibility` changed: `@stale`, cause `@claim` with the entry as subject | holds | |
| 81 | A binding's policy changed: causes `@file`, `@binding`, `@claim` in that order; under the pin one `@grant.invalidBinding` related to the other two | holds | |
| 82 | A test renamed: causes `@file` and `@selection`; under the pin one `@project.staleApproval` related to both | holds | |
| 83 | `tests/main.vib` renamed `tests/Main.vib`: `@stale` with both names as `@file` causes and each selector as a `@selection` cause; under the pin, in JSON, `@command.trap` | fails | [RI-03](#ri-03) |
| 84 | A pinned file removed after the approval: every pinned command answers `@command.trap` in JSON | fails | [RI-03](#ri-03) |
| 85 | A second module of the same name, `tests/main/extra.vib` beside `tests/main.vib`: `@module.fileDirectoryCollision`, a revision, and `approvals: []` | fails | [RI-02](#ri-02) |
| 86 | `tests/main.vib` a hard link of a file outside the tree: `@current` while the bytes are equal, `@stale` after a write through the other name | holds | |
| 87 | `tests` a junction to a directory outside the tree: `@project.invalidTargetRoot` | holds | |
| 88 | `tests/main.vib` a symbolic link to a file outside the tree: `@module.pathEscape` | holds | |
| 89 | A test file of the dependency (`gate-pure/tests/lines.vib`): it is no record of the snapshot, so the revision and the approval are unchanged | holds | |
| 90 | A newline appended to `approvals/gate.vibon`: the approval is `@current` under a new identity | fails | [RI-09](#ri-09) |
| 91 | Names in `approvals/`: `gate.VIBON`, `.gate.vibon`, `gate.vibon.bak`, and `sub/gate.vibon` are ignored; `Gate.vibon` and `nothing.vibon` are `@data.invalidValue` | holds | |
| 92 | An approval whose `toolchain` digest is another: `@stale`, cause `@toolchain`, one diagnostic under the pin | holds | |
| 93 | An import cycle, and a type error in a body, in the approved target: the approval stays `@current` and the pin is admitted before the errors are reported | holds | |
| 94 | `BAD` given to `check`, `check @gate`, `test`, `test SELECTOR`, `run`, `approve @gate`, `approve @gate --write`, `fmt PATH`, `fmt PATH --write`: each `@project.staleApproval`, exit 1 | holds | |
| 95 | `D` given to the same lines: each admitted | holds | |
| 96 | `approve @gate --write --expect-approval D`: `@tool.actionDenied` | holds | |
| 97 | A fresh approval written after a change, then the old identity given to `check`, `test`, and `run`: each `@project.staleApproval`; the new identity is admitted | holds | |
| 98 | The pin given twice: invalid input. `586a4b19`, the digest in upper case, the digest without `sha256:`, and the empty string: each `@project.staleApproval` | fails | [RI-14](#ri-14) |
| 99 | `BAD` beside a syntax error in the approved target: `check`, `test`, `run`, and `fmt` answer the pin and nothing else | holds | |
| 100 | `BAD` beside a capture fault: `check` and `test` answer the fault, `fmt` answers the pin | fails | [RI-06](#ri-06) |
| 101 | Two binary targets, each approved: `check @other` lists `@gate` as `@unchecked`; the pin of `@gate` given to `check @other` or `run @other` is refused; `run @other` under its own pin runs; an edit under the pin of `@other` that voids the approval of `@gate` is applied and names it | holds | |
| 102 | `BAD`, and the identity of a stale approval, given to `edit replace`, `edit remove`, and `edit plan` without `--write`: a plan, no refusal | fails | [RI-04](#ri-04) |
| 103 | `edit ... --write` under `D`: an edit of a pinned test, of the entry's access, and of a binding is `@tool.actionDenied` with every byte unchanged; an edit of a body of the target is written and `D` is admitted afterwards | holds | |
| 104 | The same edits without the pin: written, `voids` names the approval with its causes, and the next `check` states it `@stale` with those causes | holds | |
| 105 | `edit replace ... --write` with `BAD` and a wrong `--expect-revision`, and with `BAD` and a replacement text that does not parse | fails | [RI-08](#ri-08) |
| 106 | `fmt` of a pinned module whose bytes it changes: the preview's `voids` is `[]` as the chapter's table says; `--write` under the pin is `@tool.actionDenied` with nothing written; without it the write names the approval in `voids` | holds | |
| 107 | `fmt PATH` without `--write` under the identity of an approval that is stale by a file or a binding: `@command.trap` in JSON | fails | [RI-03](#ri-03) |
| 108 | `fmt tests/main.vib --write` beside a capture fault: written, `voids: []` | fails | [RI-05](#ri-05) |
| 109 | An approval addressed by a writer: `fmt approvals/gate.vibon --write` and an `edit` whose subject begins `@"approvals/gate.vibon"` are invalid input | holds | |
| 110 | `approve @gate --write` while a type error stands in the target, in a test, or in the dependency: refused with the diagnostic, the file unchanged | holds | |
| 111 | `approve @app` on a library target: invalid input, no directory created | holds | |
| 112 | A test run without the admission: from the command line a selector and the whole suite are refused under `BAD`; in the engine `run_tests_in` calls `admit_test_run` before anything else and the runner has no other caller than `vibra-cli` and the conformance runner | holds | |
| 113 | The relation a test result states: `@equal` for the approved selection, `@part` for one test of it, `@covers` after a test is added, `@other` after a rename | holds | |
| 114 | `run @gate -- DIR` under `D`: admitted, startup begins; under `BAD`: `@project.staleApproval` and no startup record | holds | |
| 115 | The recipe identities of the approval document against those of the startup record of that run: equal for each binding the startup reached | holds | |
| 116 | `approve @gate` with `GATE_METRICS` set and from another working directory: equal bytes | holds | |
| 117 | The revision stated beside a capture fault, across trees that differ in sources, tests, a dependency's module, and approvals: one value | fails | [RI-02](#ri-02) |
| 118 | The `approvals` of an `edit` envelope against the `voids` of its plan | fails | [RI-07](#ri-07) |
| 119 | `query` and `eval` given `--expect-approval`: invalid input, as the chapter's list of commands that take it says | holds | |
| 120 | A lock that the snapshot reads | not run | no dependency of this release is captured with a lock; `approval::pinned` keeps every `Lock` record by its kind |
| 121 | A `policy` record changed under an approval | not run | no tree in reach has one; `approval::pinned` leaves the kind out and the recipe identity covers the normalized policy |
| 122 | An approval's state when the check stops at a limit | not run | no tree in reach passes the nesting limit; `semantic::entry_claims` returns no claim when the check did not run |

Probe 50 cannot be reached from the command line, because the library is
embedded. It ran as one temporary test beside the tests of
`crates/vibra-workspace/tests/it/witness.rs`, with
`cargo test --locked --offline -p vibra-workspace --test it
ri23_std_text_change -- --nocapture`, and the test is not in the repository.
Its text:

```rust
#[test]
fn ri23_std_text_change() {
    use vibra_resolve::{EmbeddedUnit, SourceModule};
    let dir = project(
        "ri23-std",
        &[(
            "src/app/main.vib",
            "fn f takes {s: Str} returns n: U64 do return Str.length(s) endfn\n\nfn g returns n: I32 do return 1i32 endfn\n",
        )],
    );
    let found = inputs(dir.path());
    assert!(!found.errors);
    let before =
        witnesses(&found.input, &found.resolution, &found.edges).expect("witnesses");
    let with = |path: &str, from: &str, to: &str| {
        let embedded = found.input.embedded();
        let mut hits = 0;
        let modules = embedded
            .modules()
            .iter()
            .map(|module| {
                let text = String::from_utf8(module.bytes().to_vec()).expect("utf-8");
                if module.path() == path && text.contains(from) {
                    hits += 1;
                    SourceModule::new(
                        module.path(),
                        module.source_id(),
                        text.replacen(from, to, 1),
                    )
                } else {
                    module.clone()
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(hits, 1, "{path} {from}");
        let input = ResolveInput::new(
            found.input.package().clone(),
            found.input.units().to_vec(),
            EmbeddedUnit::new(
                embedded.package().clone(),
                embedded.name(),
                modules,
                embedded.prelude().to_vec(),
            ),
        );
        let resolution = vibra_resolve::resolve(&input);
        witnesses(&input, &resolution, &found.edges).expect("witnesses")
    };
    let reached = with("@std.str", "symbol \"str.length\"", "symbol \"str.len2\"");
    let unreached =
        with("@std.bytes", "symbol \"bytes.length\"", "symbol \"bytes.len2\"");
    for path in ["@app.main.f", "@app.main.g", "@std.str.Str.length"] {
        println!(
            "RI23 {path} before {} reached {} unreached {}",
            witness(&before, path),
            witness(&reached, path),
            witness(&unreached, path)
        );
    }
    assert_ne!(witness(&before, "@app.main.f"), witness(&reached, "@app.main.f"));
    assert_eq!(witness(&before, "@app.main.g"), witness(&reached, "@app.main.g"));
    assert_eq!(witness(&before, "@app.main.f"), witness(&unreached, "@app.main.f"));
}
```

It printed:

```text
RI23 @app.main.f before sha256:dc78b2175d7515ae096132ece90fcab8911ed3ccb91ef0bc1cafbcac976eb674 reached sha256:7f730a81cd91a115e9f95d75c7adca790f8c07b682d6dd2a7440473918277d03 unreached sha256:0b08679f3ec74914b1def6be9e76f09e1564e48d606bba7126cc94eeb9c934a4
RI23 @app.main.g before sha256:e1f8e6885bf1a2821285f07f587058ce912ae603d80907cb28956d16110d954b reached sha256:cc5cca4635733f96b26243a82f89bb905c70d56d1840bf088af046672747ffc4 unreached sha256:14140791bae57bb8e8a878a3e9252bcc5bca350c2540bfb10e57d77a59641109
RI23 @std.str.Str.length before sha256:0c1f480faa48c8bf88457fd8d619fdc56e3668d87142857a6d2dbc0d333e73a5 reached sha256:3cb002e5bea811460cdcc739388fc48182c96a64bd9960f1ce120cd74d44e27b unreached sha256:caa7b1fefc7eac773778a4a9bf4c984dd653b72e4e2e713a305920cdb7598db2
```

The first assertion holds and the two that expected an unchanged witness
fail: the witness of `f` changes with the text of `Str.length`, and so does
that of `g`, which names only `I32`, and each changes again with a text of
`@std.bytes`. The declarations of the library reach one another, so a
change of library text changes the witness of every dependent, which is the
row of the table of
[Q6](../spec-questions.md#q6-what-each-hash-survives). No dependent keeps a
witness it should lose.

One observation beside the probes is outside the classes of this review and
is recorded for the step that fixes: with the entry of `@gate` made private,
`check @other` reports the two `@name.privateAccess` errors of
`tests/main.vib`, and `run @other` under its own, current pin is refused by
them. A type error in a test is not reported by `check @app`. Chapter 05
says "`check @app` covers that target only, not `@tests`".

## 4. The vectors

The script below uses the system's SHA-256 and no code of the engine. It
hashes a framing text, one zero byte, and the canonical bytes of a record,
or, for a declaration identity and a revision, the framing text, one zero
byte, and byte strings each preceded by its length as a big-endian 64-bit
integer.

```powershell
$utf8 = [System.Text.UTF8Encoding]::new($false)
function Sha256Hex([byte[]]$bytes) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    'sha256:' + (-join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }))
}
function Be64([uint64]$n) { $b = [BitConverter]::GetBytes($n); [Array]::Reverse($b); , $b }
function Framed([string]$framing, [string]$canonical) {
    Sha256Hex ([byte[]]($utf8.GetBytes($framing) + [byte]0 + $utf8.GetBytes($canonical)))
}
function Counted([string]$framing, [string[]]$parts) {
    $bytes = [System.Collections.Generic.List[byte]]::new()
    $bytes.AddRange($utf8.GetBytes($framing)); $bytes.Add(0)
    foreach ($p in $parts) { $b = $utf8.GetBytes($p); $bytes.AddRange((Be64 $b.Length)); $bytes.AddRange($b) }
    Sha256Hex $bytes.ToArray()
}
function DeclarationIdentity($package, $version, $module, $owner, $kind, $name) {
    Counted 'vibraDeclarationIdentityV2' @($package, $version, $module, $owner, $kind, $name)
}

$hello = DeclarationIdentity 'hello' '0.1.0' '@hello.main' '' '@proc' 'main'
"declaration  $hello"

$claim = '{format: @claim.v2 declaration: "' + $hello + '" kind: @proc access: @public ' +
    'signature: {binders: [] typeInfo: {kind: @proc parameters: [] labels: [:] ' +
    'result: {kind: @declared path: @std.process.ExitCode seed: "' + $hello + '" arguments: []} ' +
    'effects: {roots: []}}} defaults: [:] guards: [] implementations: [] targets: []}'
"claim        $(Framed 'vibraClaimIdentityV2' $claim)  ($($utf8.GetByteCount($claim)) canonical bytes)"

$witness = '{format: @witness.v2 members: [{path: @hello.main.main declaration: "' + $hello + '" ' +
    'body: "proc main returns code: ExitCode do return ExitCode(0u8) endproc" uses: [] choices: []}] dependencies: []}'
"witness      $(Framed 'vibraWitnessIdentityV2' $witness)  ($($utf8.GetByteCount($witness)) canonical bytes)"

$records = @(
    @('project', 'project.vibon', 'project'),
    @('source', 'src/main.vib', 'fn f returns answer: Str do return "ok" endfn'),
    @('toolchain', '@toolchain', 'toolchain'))
$bytes = [System.Collections.Generic.List[byte]]::new()
$bytes.AddRange($utf8.GetBytes('vibraWorkspaceRevisionV2')); $bytes.Add(0); $bytes.AddRange((Be64 $records.Count))
foreach ($r in $records) { foreach ($p in $r) { $b = $utf8.GetBytes($p); $bytes.AddRange((Be64 $b.Length)); $bytes.AddRange($b) } }
"revision     $(Sha256Hex $bytes.ToArray())"

$title = DeclarationIdentity 'gate' '0.1.0' '@gate.tally' '' '@fn' 'title'
$str = DeclarationIdentity 'std' '0.0.2' '@std.str' '' '@type' 'Str'
$strType = '{kind: @declared path: @std.str.Str seed: "' + $str + '" arguments: []}'
$titleClaim = '{format: @claim.v2 declaration: "' + $title + '" kind: @fn access: @private ' +
    'signature: {binders: [] typeInfo: {kind: @fn parameters: [' + $strType + '] labels: [:] result: ' + $strType + '}} ' +
    'defaults: [:] guards: [] implementations: [] targets: []}'
"gate title   declaration $title"
"gate Str     declaration $str"
"gate title   claim       $(Framed 'vibraClaimIdentityV2' $titleClaim)"

"approval     sha256:" + (Get-FileHash -Algorithm SHA256 $args[0]).Hash.ToLower()
```

Run with the path of `approvals/gate.vibon` of `base`, it printed:

```text
declaration  sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad
claim        sha256:ee7305039b18bffa7745b5a96ed3790419bb8d26782a75558a3c5a354004302a  (436 canonical bytes)
witness      sha256:9076ce3d767feabf024770671dd09ada2af942a348e3deea2e860f9e4728e326  (255 canonical bytes)
revision     sha256:5fdc01744c45544c5765d4ec386b7a45bb990bc4b4c0ca415493546c7f36c8ec
gate title   declaration sha256:00213542de47165be70ab9ee95d46deaaff9da0986ddcaa6ee400715bb6a9a97
gate Str     declaration sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a
gate title   claim       sha256:f9e922d196e58b13d09cd739c5b08d39d0a180dbcfa0390aec1c06fd10f9aa6d
approval     sha256:586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87
```

The first four lines are the vectors of chapters 02 and 05, with the byte
counts chapter 05 states. The real declaration is `fn title` of
`src/gate/tally.vib` in `examples/gate`,
`fn title takes {name: Str} returns shown: Str do … endfn`, a private
function with no default, no guard, no implementation, and no target. Its
`@claim.v2` record is written by hand from the chapter's table, its
identity and the seed of `Str` from the six parts of each anchor (the
library is the package `std` of version `0.0.2`, as `stdlib/manifest.vibon`
says). `query @gate.tally.title --expand declarations` states the `id`
`sha256:00213542…6a9a97`, the seed `sha256:29dc0596…0b1d8a` in its signature
record, and the `claimIdentity` `sha256:f9e922d1…f9aa6d`: the three values
the script computed. The last line is the identity every envelope states for
the approval of `base`.

## 5. The invariants

Each paragraph says what the review did to break the row, what happened,
and whether the layer the table names enforces it.

**I1, the anchor.** Probes 23, 24, 28, and 58. A body edit and a member's
body edit keep every `id`; a rename and a move to another module give a new
one; the six parts hashed by hand give the tool's `id` for a declaration of
the package and for one of the library. The row holds, and
`vibra-resolve::identity` is the one place the value comes from.

**I2, the claim.** Probes 1 to 42, 51, 53 to 55, 58, and 59. Comments,
layout, line endings between tokens, the checkout's path, and the drive
letter leave a claim; a signature, a bound, a default, a guard, a
representation, a member, a case, an interface's member or associated type,
and an entry's binding change it; a claim built by hand equals the tool's.
The row does not hold for one part of the contract: an implementation
written in an interface for a builtin type, with the choices it makes, is in
no claim ([RI-01](#ri-01)). `identity::claim` enforces the rest. Three
things the row does not name are equal under a change and recorded for a
decision: the order of fields and cases ([RI-10](#ri-10)), a member's
default in its owner's claim ([RI-11](#ri-11)), and a module
([RI-12](#ri-12)).

**I3, the witness.** Probes 1 to 25, 28, 43 to 50, 58, and 60 to 68. Every
edit of a body reached the witness of every dependent the probes built: a
caller, a caller's caller, a module three imports away, the selected
implementation member, a default member, the conformance a bound relies on,
a dependency package, and the library. An unrelated declaration kept its
witness in each tree of the package. Two imports that exchange names change
the caller's witness with its text unchanged. The review found no change of
meaning that keeps a witness. `identity::witness` enforces the row.

**I4, the revision.** Probes 10, 53 to 55, 58, 89, and 117. The vector of
the chapter is reproduced; a change of line endings is a new revision while
claim and witness stay; the path and the drive letter are not hashed. The
row holds for a snapshot. It does not hold for the value the envelope
carries when the capture stopped at a fault: that value hashes the project
file and the toolchain record alone ([RI-02](#ri-02)). The deciding code is
`WorkspaceCapture`, not `vibra-workspace::revision`, which hashes what it is
given.

**I12, the approval and the pinned set.** Probes 70 to 93. Every member of
the pinned set the probes could reach makes the approval stale with the
right cause: the project file, the dependency's project file, a module of
the dependency, a module added to it, a test module, a helper no test
names, a fixture constant, a renamed test, a renamed file, the toolchain
digest, a binding, and the entry's claim. A module of the approved target
does not. A link either carries its bytes into the digest or is refused.
`approval::pinned` and `approval::state` enforce the row wherever a snapshot
exists. Beside a capture fault no state is computed and the envelope lists
no approval ([RI-02](#ri-02)), and an `edit` states less than it decided
([RI-07](#ri-07)).

**I13, an approval refuses nothing and a pin does.** Probes 94 to 110.
Without the pin a stale approval is a stated fact and no diagnostic; an
edit that voids an approval is applied and its plan and its result name the
approval and every cause; with the pin an edit of a pinned test, of the
entry's claim, or of a binding is refused with every byte unchanged, and an
edit of a body is written. `approval::voided`, `pin::admit`, and
`pin::admit_result` enforce this for a writer. Two things break the row's
words: a preview of an `edit` is not refused by a pin that does not hold
([RI-04](#ri-04)), and a write of a pinned module beside a capture fault
names no approval ([RI-05](#ri-05)).

**I14, a tool grants no authority.** Probes 71, 111, and 116, and reading.
`present.rs` constructs no context and asks no driver; `approve` on a tree
whose notes directory does not exist presents the same bytes; the approval
decoder yields a record. The review found no path from `approve`, a query,
or an approval document to an acquisition. The row holds.

**I20, authority is presented from the project file alone.** Probes 57,
115, and 116. The bytes of `approve @gate` do not change with fifteen
environment variables, with `GATE_METRICS`, which the program reads, or with
the working directory. The recipe identities the approval document carries
equal those of the startup record of a run, for each binding the startup
reached before it failed on a directory the probe did not create (two of
seven). The row holds as far as the probes reach.

**I21, one fault is reported once.** Probes 81, 82, 92, and 97. A changed
binding under the pin is one `@grant.invalidBinding` at the recipe, related
to the changed file and to the claim; a changed test, a renamed test, and a
changed toolchain are one `@project.staleApproval` each, related to every
cause. No probe produced two errors for one approval. `pin::admit` enforces
the row.

**I26, the pin.** Probes 94 to 108 and 112. A pin that names no approval, a
replaced approval, and a stale approval refuse `check`, `check TARGET`,
`test`, a selected test, `run`, `approve`, `fmt`, and every `--write`; the
approval of another target does not admit `check TARGET` or `run TARGET`; a
renewal under its own pin is refused; an empty `voids` admits nothing,
since a writer is decided on its result's state. Three paths do not do what
the row says: an `edit` preview decides nothing ([RI-04](#ri-04)), a capture
fault is answered before the pin by four commands ([RI-06](#ri-06)), and
the refusal is a trap in JSON when a related document has no text in the
response ([RI-03](#ri-03)). In each of the last two the command still does
nothing.

**I27, a test result names its approval and its relation.** Probes 112 and
113. A whole-suite run and a selected run both pass through
`admit_test_run`; the payload states `@equal`, `@part`, `@covers`, and
`@other` where each applies. The row holds.

## 6. The findings in full

The library project of the probes is this `project.vibon`, with one module
`src/app/main.vib`:

```vibon
{format: @project.v2 package: {name: "hello" version: "0.1.0"} targets: [{name: @app kind: @lib root: "src/app"}] dependencies: [:]}
```

### RI-01

**An implementation written in an interface for a builtin type is in no
claim.** Class `identity`, severity blocker.

Probe. Tree A is the library project with this module; tree B has
`type Item of U16 endtype` in place of `type Item of U8 endtype`:

```vibra
interface Source
  type Item endtype
  fn size takes {value: Self} returns n: I32 endfn
  impl I32
    type Item of U8 endtype
    fn size takes {value: Self} returns n: I32 do return value endfn
  endimpl
endinterface
```

```text
vibra --format json --workspace A query @workspace --expand declarations
vibra --format json --workspace B query @workspace --expand declarations
vibra --format json --workspace A edit replace @app.main.Source TEXT
```

`TEXT` is the module of tree B as a string literal.

Observed. Both trees check clean. The interface's facts in A and in B:

```text
A claimIdentity sha256:434ce2e597de9e36ee58be6665bfee585711b58f647413b2f1147954ef8d5a6a
B claimIdentity sha256:434ce2e597de9e36ee58be6665bfee585711b58f647413b2f1147954ef8d5a6a
A witnessIdentity sha256:fcad3a001005b1a06ee24db66dbd70f603318d6f85ce164cd47d9fc00f7f9ca2
B witnessIdentity sha256:715356bac3bdada44cbbc92963384195fd46434aab3845c9a1fcdc7a9d8713d3
```

The plan's `postconditions` hold one record, of kind `@witness`:

```json
{"declaration":"sha256:144513e9b6316667f1a2a1379420b5f6da4638abd855e204ee6be2850bd243d6","kind":"@witness","subject":null,"before":"sha256:fcad3a001005b1a06ee24db66dbd70f603318d6f85ce164cd47d9fc00f7f9ca2","after":"sha256:715356bac3bdada44cbbc92963384195fd46434aab3845c9a1fcdc7a9d8713d3","uses":[{"site":23,"before":"sha256:597d3621e0ce7e478ae1b684ec088f17daf226c81c82a7bb37ffb24faf90182b","after":"sha256:c3c676432b632362215de12e88f31c5fe38dad575f9b52e35f352861c00ea0ae"}]}
```

The same pair with `impl Str` gives two claims,
`sha256:2ec4b28f…bff223` and `sha256:5ef992be…53b396`, and its plan states
a `@claim` record. Across nine receivers the claim is equal for `I32`,
`U8`, `Char`, `F64`, and `List(I32)` and differs for `Bool`, `Str`,
`Bytes`, and `Option(I32)`. Adding the whole `impl I32` block, or an
`impl List(I32)` block, to an interface that has none leaves its claim
equal too.

Contradicted. Chapter 05, the `implementations` field of `@claim.v2`:
"every implementation written in the declaration". The same chapter:
"Changing a guard, a consequence, a test, or an implementation's choice is
never a witness-only change." Row I2 names "implementation choice" among
what changes a claim.

Decided by. `interface_parts` and `impl_targets` in
`crates/vibra-workspace/src/identity/claim.rs`. `impl_targets` gives, for a
target whose head resolves, the identity of the declaration it resolves to;
`interface_parts` keeps an implementation when the identity of its
receiver's declared type is among those targets or when the target equals
the canonical bytes of its receiver. A builtin receiver has no declared
type, and its head resolves to a library declaration whose identity is not
those bytes, so the record is dropped.

Reach. No approval pins an interface's claim, and the witness differs. A
plan, and anything that reads `@claim` to learn that a contract changed,
states a change of this kind as witness-only. A fix must make the claim of
an interface differ whenever an implementation written in it, for any
receiver the checker accepts, is added, removed, or changes a choice.

### RI-02

**Beside a capture fault the envelope states one revision for different
trees, and no approval.** Class `identity`, severity blocker.

Probe. Four trees, each a copy of `base` with one fault of the capture:

1. `tests/main/extra.vib` added, holding
   `fn unused returns n: I32 do return 1i32 endfn`
   (`@module.fileDirectoryCollision`);
2. `approvals/gate.vibon` renamed `approvals/Gate.vibon`
   (`@data.invalidValue`);
3. a copy of `approvals/gate.vibon` added as `approvals/nothing.vibon`
   (`@data.invalidValue`);
4. tree 1 with `// note` appended to `src/gate/tally.vib`, to
   `tests/main.vib`, and to `gate-pure/src/gatePure/lines.vib`.

```text
vibra --format json --workspace TREE check
vibra --format json --workspace TREE test
vibra --format json --workspace TREE run
vibra --format json --workspace TREE approve @gate
vibra --format json --workspace TREE fmt src/gate/main.vib
vibra --format json --workspace TREE query @gate.main.main
```

Observed. In each of the four trees `check`, `test`, `run`, `approve`, and
`fmt` answer with

```text
"workspaceRevision":"sha256:f153cd88430e33e2b2835afe2392a8bcaa3856ca45fe40f9476d7f95de0fc105"
"approvals":[]
```

and `query` answers `"workspaceRevision":null`. The value changes when a
newline is appended to `project.vibon`
(`sha256:347245e5…d5c3c0`) and then stays when the approval is removed.
`base` itself is `sha256:7a2f1e11…53e9df`. A writer admits the value:
`fmt src/gate/main.vib --write --expect-revision
sha256:f153cd88…0fc105` in tree 1 writes, and a wrong `--expect-revision`
is `@tool.stalePlan`.

Contradicted. [Q61](../spec-questions.md#q61-the-approvals-an-envelope-states):
"a command that takes no snapshot (`help`, `reference`, a diagnostic-code
query, a command whose capture failed, a busy package) asserts nothing and
carries `approvals: []` with `workspaceRevision: null`". Chapter 05:
"`workspaceRevision` … hashes captured input bytes" and "Every admitted
input contributes a record". Chapter 05 on `approvals`: "it is empty when
no approval exists or no snapshot was taken".

Decided by. `WorkspaceCapture::capture_through` in
`crates/vibra-workspace/src/format_plan.rs`: when the snapshot is an error
and the project decoded, `revision` is `workspace_revision` over the
`project` record and the toolchain record. `vibra-cli/src/render.rs` copies
it into the response; `vibra-cli/src/query.rs` sets it to `None`.

Reach. Trees that differ in the program's sources, in the tests, in a
dependency's module, and in the approvals have one `workspaceRevision`, and
`--expect-revision` cannot tell them apart; the tree holds an approval and
the envelope, with a revision, lists none. The report of step 14 states the
value as the design of step 02 ("A walk failure keeps the revision of the
project and toolchain records by step 02's design"), beside the sentence of
Q61. A fix must make a command whose capture failed carry no revision, or a
revision that changes with every byte the capture read.

### RI-03

**A refusal of the pin answers `@command.trap` in JSON when a related
document has no text in the response.** Class `presentation`, severity
major.

Probe A, a pinned file that is gone. `base`, then:

```text
(write tests/helper.vib: fn unused returns n: I32 do return 1i32 endfn)
vibra --format json --workspace TREE approve @gate --write
(delete tests/helper.vib)
vibra --format json --workspace TREE check --expect-approval N
```

`N` is the identity the write stated,
`sha256:421ea72c78060f0a7c9cd5e340456f846a71ef1fe9f1413a0d3c14d8b064a101`.
The same with `test`, `run`, `fmt src/gate/main.vib`, and `approve @gate`
in place of `check`, and with `tests/main.vib` renamed `tests/Main.vib`
under `D`.

Probe B, `fmt` without `--write`. `base` with `// note` appended to
`tests/main.vib`, the file still there:

```text
vibra --format json --workspace TREE fmt src/gate/main.vib --expect-approval D
vibra --workspace TREE fmt src/gate/main.vib --expect-approval D
vibra --workspace TREE check --expect-approval D
```

The same with a binding's policy changed in `project.vibon` in place of the
comment.

Observed. Probe A, every command, exit 5; standard error and standard
output:

```text
internal error: no line index was supplied for related source document "tests/helper.vib"
{"schemaVersion":2,"toolVersion":"0.0.1","command":"check","workspaceRevision":"sha256:dd5af10b…","status":"unknown","result":"@command.trap","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
```

Without the pin the same tree states the approval `@stale` with cause
`@file` `tests/helper.vib`. In the human format the refusal is printed:

```text
approvals/gate.vibon:1:10: @error @project.staleApproval: the pinned approval `sha256:421ea72c78060f0a7c9cd5e340456f846a71ef1fe9f1413a0d3c14d8b064a101` of `@gate` is @stale
```

Probe B, the JSON line, exit 5:

```text
internal error: no line index was supplied for related source document "tests/main.vib"
{"schemaVersion":2,"toolVersion":"0.0.1","command":"fmt","workspaceRevision":"sha256:7417bdb4342f566c5757200652746053480305a258b946fadad91db5a187ebaf","status":"unknown","result":"@command.trap","diagnostics":[],…,"approvals":[],"payload":{…}}
```

The human `fmt` line gives the position `approvals/gate.vibon:1:1`, the
human `check` line `approvals/gate.vibon:1:10`. `check`, `test`, `run`,
`approve`, and `fmt … --write` on the tree of probe B answer
`@project.staleApproval`, exit 1. `fmt` under an approval that is stale by
its toolchain alone answers `@project.staleApproval`.

Contradicted. Chapter 05: "the approval must exist, be current for the
snapshot, and be the approval of the command's target or in force for its
own, else `@project.staleApproval`". Chapter 07, the row of the code:
"related to each voiding cause and, for a pinned file, offset 0 of that
file". The envelope's `approvals` "lists `{target, identity, state,
causes}` for every approval document the checked snapshot holds".

Decided by. The diagnostic is built by `pin::admit` in
`crates/vibra-workspace/src/approval/pin.rs` with a related span at offset 0
of each changed pinned file. The JSON renderer needs the text of every
document a span names
(`crates/vibra-schema/src/diagnostic.rs`, "no line index was supplied for
related source document"). The response holds the snapshot's records
(`vibra-cli/src/render.rs`), so a file that is absent from the snapshot is
missing; the response of `fmt` without `--write` holds the formatted
document alone.

Reach. The command refuses in every case, so nothing runs under a pin that
does not hold. A repair loop that reads JSON is told of a toolchain defect,
with no diagnostic, no cause, and no approval, exactly when the pinned
evidence was removed or when it formats a file after the approval went
stale. A fix must make every pinned refusal the one diagnostic of the
chapter in both formats, with the approvals stated, whatever documents its
related spans name.

### RI-04

**An `edit` preview does not decide the pin.** Class `pin`, severity major.

Probe. `base`:

```text
vibra --format json --workspace base edit remove @gate.main.report --expect-approval BAD
vibra --format json --workspace base edit plan OPS --expect-approval BAD
vibra --format json --workspace base check --expect-approval BAD
```

`OPS` is this list, given as one argument:

```vibon
[{kind: @replace subject: @"project.vibon".targets.(@gate).grants.(@out) text: "{provider: @host.io.stdout resource: {kind: @processStream} after: [@args]}"}]
```

Then `base` with `// note` appended to `tests/main.vib`, so that `D` is
stale:

```text
vibra --format json --workspace TREE edit plan OPS --expect-approval D
vibra --format json --workspace TREE check --expect-approval D
vibra --format json --workspace TREE edit plan OPS --write --expect-approval D
```

Observed. `edit plan OPS --expect-approval BAD`: exit 0, `@command.ok`,
`diagnostics: []`, a plan of one document whose `voids` names the approval.
`edit remove … --expect-approval BAD`: a plan of one document and no
`@project.staleApproval` (exit 1 for the plan's resulting diagnostics).
`check --expect-approval BAD`: exit 1, `@project.staleApproval`, "the
pinned approval `sha256:0000…0000` is not among the approvals found". On
the second tree `edit plan OPS --expect-approval D` is exit 0,
`@command.ok`, with the envelope stating the approval `@stale`;
`check --expect-approval D` and the `--write` line are
`@project.staleApproval`.

Contradicted. Chapter 05: "A mutating command previews unless `--write` is
given", and "`check`, `test`, `run`, and every mutating command take
`--expect-approval DIGEST` at most once; with it one decision is made
before the command does anything, a syntax-only `fmt` included".
[Q40](../spec-questions.md#q40-the-approval-pin-and---expect-approval):
"Admission is one function, `approval::pin::admit`, called before a command
does anything, every command given the pin included". Row I26.

Decided by. `preview` in `crates/vibra-cli/src/edit/plan.rs` captures,
calls `vibra_workspace::edit::plan`, and answers; neither reads
`invocation.expectations()`. `fmt` without `--write` does decide the pin
(`plan_format` in `crates/vibra-workspace/src/format_plan.rs`).

Reach. Nothing is written, and the `--write` of the same plan is refused. A
caller that supplies the pin on every command is answered `@command.ok`,
with a plan, by a workspace its pin does not hold for. A fix must make
every `edit` line given the pin decide it before it plans.

### RI-05

**Beside a capture fault `fmt --write` changes a pinned module and states
`voids: []`.** Class `approval`, severity major.

Probe. `base` with `tests/main/extra.vib` added (the first tree of
[RI-02](#ri-02)) and `assert.equal(2u8 code)` in `tests/main.vib` rewritten
with four spaces between the arguments:

```text
vibra --format json --workspace TREE fmt tests/main.vib --write
vibra --format json --workspace TREE fmt tests/main.vib --write --expect-approval D
```

The same with `approvals/nothing.vibon` in place of the added module.

Observed. Without the pin, exit 0:

```text
"result":"@command.ok" … "approvals":[] …
"payload":{"path":"tests/main.vib","changed":true,"written":true,"durable":true,"text":null,"voids":[]}
```

`tests/main.vib` is in the pinned set of `approvals/gate.vibon`, which is
in the tree, and its bytes changed. With the pin, exit 1,
`@project.staleApproval`, "the pinned approval `sha256:586a4b19…963a87` is
not among the approvals found", nothing written. On `base` without the
fault the same write states the approval in `voids` with cause `@file`.

Contradicted. Chapter 05: "Whether a formatted file voids an approval is
decided by the pinned set alone: a syntax-only file is in no pinned set and
voids nothing, while a project file or a module an approval pins is, so
`fmt --write` that changes its bytes carries the approvals it voids and why
in `voids`, as a plan does". The chapter says of a plan that `voids` is
empty when "the state before had no snapshot", and marks such a plan
`complete: false`; the `fmt` payload has no such field.

Decided by. `plan_format` in `crates/vibra-workspace/src/format_plan.rs`
and the one-document plan of `crates/vibra-workspace/src/edit/apply.rs`:
with no snapshot before, no approval state exists and
`approval::voided` has nothing to compare.

Reach. Under the pin the write is refused. Without it a writer changes
pinned evidence and its result says no approval is voided and none exists;
once the fault is removed the approval is `@stale`. A fix must make a write
of a module in an approval's pinned set either name the approval or say
that it could not decide.

### RI-06

**Beside a capture fault `check`, `test`, `run`, and `approve` answer the
fault before the pin; `fmt` answers the pin.** Class `pin`, severity minor.

Probe. The first tree of [RI-02](#ri-02):

```text
vibra --format json --workspace TREE check --expect-approval BAD
vibra --format json --workspace TREE test --expect-approval BAD
vibra --format json --workspace TREE fmt src/gate/main.vib --expect-approval BAD
```

Observed. `check` and `test`: exit 1, one diagnostic,
`@module.fileDirectoryCollision`. `fmt`: exit 1, one diagnostic,
`@project.staleApproval`. With `approvals/Gate.vibon` in place of the
collision, `check` and `test` under `D` answer `@data.invalidValue`.

Contradicted. Chapter 05: "it refuses as `@project.staleApproval` … before
anything else". Q40: "else `@project.staleApproval` … before anything
else".

Decided by. `run` in `crates/vibra-cli/src/check.rs`: when the capture has
no snapshot it reports the capture's diagnostics and returns before
`check_snapshot`, where the pin is decided. `plan_format` decides the pin
from the approvals found, which are none.

Reach. Every command refuses. The two paths give a caller two different
reasons for one tree. A fix must make the commands agree on which is
reported.

### RI-07

**The envelope of an `edit` states less than the edit's own check
decided.** Class `approval`, severity minor.

Probe. `base`, with `OPS` of [RI-04](#ri-04):

```text
vibra --format json --workspace base edit plan OPS --write
vibra --format json --workspace base check
```

and, on a fresh copy, an edit of a body under the pin:

```text
vibra --format json --workspace base edit replace @gate.main.meanText TEXT --write --expect-approval D
```

Observed. The applied result of the first line: the plan's `voids` holds
the causes `@file` `project.vibon`, `@binding` `@out`, and `@claim`; the
same envelope's `approvals` holds `@stale` with `@file` and `@binding`
only; the `check` that follows states all three. The second line is
admitted and written, and its envelope states the approval `@unchecked`. A
preview of any edit states `@unchecked` where `check` states `@current`,
and `@unchecked` where `check` states `@stale` by the claim alone.

Contradicted. Chapter 05: "`@unchecked` is stated only when no cause is
known and the one undecided cause, the entry's claim, needs a check that
was not run", and `causes` is "the list of every voiding cause that is
independently known". The plan's check ran, and for a write under the pin
`admit_result` decided the state.

Decided by. `approval::state(snapshot, None)` in `answered`
(`crates/vibra-cli/src/edit/plan.rs`), in `respond`
(`crates/vibra-cli/src/edit/write.rs`), and after the apply in
`crates/vibra-workspace/src/edit/apply.rs`.

Recorded. The report of step 20 notes that "`edit --write` and
`fmt --write` state approvals with `approval::state(.., None)`" and asks,
in its first question, whether a written envelope should state
`@unchecked` "as `edit --write` states".

### RI-08

**Whether the pin is decided before the expected revision and before a
syntax rejection.** Class `specification`, severity minor.

Probe. `base`, with `TEXT` the text of `fn meanText` and a comment added:

```text
vibra --format json --workspace base edit replace @gate.main.meanText TEXT --write --expect-approval BAD --expect-revision BAD
vibra --format json --workspace base edit replace @gate.main.meanText OPEN --write --expect-approval BAD
vibra --format json --workspace base edit replace @gate.main.meanText TEXT --write --expect-approval BAD
```

`OPEN` is the string `"fn meanText ("`.

Observed. The first: `@tool.stalePlan`. The second: two
`@syntax.unmatchedDelimiter`. The third: `@project.staleApproval`. Nothing
is written by any.

The two texts. Chapter 05: the pin "refuses as `@project.staleApproval` …
before anything else". Q40: admission is one function, "called before a
command does anything, every command given the pin included". Chapter 05,
the steps of a command given
`--write`: "2. capture, compute the plan, and render the largest result the
write can end with … 3. verify the expected revision and admit the pin on
the pre-state and on the result". The tool follows the steps. The review
does not decide which sentence governs a writer.

### RI-09

**An approval document whose bytes are not canonical.** Class
`specification`, severity minor.

Probe. `base` with one LF appended to `approvals/gate.vibon`:

```text
vibra --format json --workspace TREE check
vibra --format json --workspace TREE check --expect-approval D
```

Observed. The approval is `@current` with the identity
`sha256:c54a982a98e0da34b13ec5aabf4a8e636a88feac4c975c67586d4e96175c4358`,
the SHA-256 of the file. Under `D`, the SHA-256 of the document's canonical
bytes, the command is `@project.staleApproval`. The approval documents of
the conformance corpus, such as those of
`V2-GRANT-approval-two-targets-shared-tests`, are laid out over many lines
and are read as current.

The two texts. Chapter 05: "The document's identity is `sha256:` and the
SHA-256 of its canonical bytes, which are the file's bytes." For a file
whose bytes are not the canonical bytes of the record it holds, the first
half gives `D` and the second gives the file's hash. Q7 adds "so a person
computes it with any hashing tool". No text says that such a file is
rejected. `Approval::decode` in `crates/vibra-workspace/src/approval.rs`
takes the digest of the bytes as captured. The review does not decide
whether such a document is a fault or an approval under the file's hash.

### RI-10

**The order of a type's fields and cases is in no claim.** Class
`specification`, severity minor.

Probe. Two pairs of library projects:

```vibra
type User of {name: Str id: I32} visibility @public endtype
```

```vibra
type User of {id: I32 name: Str} visibility @public endtype
```

and a type with `case circle` then `case square` against the two cases
exchanged.

Observed. Each pair has one claim for the type
(`sha256:4cb830ef…` for `User`, `sha256:2ee72ad1…` for the type with
cases) and two witnesses. The signature record of `User` is, in both
trees, `{binders: [] typeInfo: {kind: @record fields: {id: @i32 name: …}}}`.

The two texts. Chapter 02: "A declared type keeps its declaration order
for fields and cases; that order fixes discriminants, rendering, and
comparison order." Chapter 06 encodes a record's fields "in canonical name
order", and chapter 05 sorts `members` "by the UTF-8 bytes of `name`". The
table of Q6 has no row for the order. The review does not decide whether
an order that fixes comparison and rendering is part of what a claim says.

### RI-11

**A member's labelled default and the owner's claim.** Class
`specification`, severity minor.

Probe. Two library projects that differ in `be 2i32` against `be 3i32`:

```vibra
type Box of {n: I32}
  visibility @public
  fn scale takes {self: Self} labelled {by: I32 be 2i32} returns r: I32 visibility @public do return by endfn
endtype
```

Observed. The claim of `scale` differs
(`sha256:a87d1817…` and `sha256:456fee81…`). The claim of `Box` is
`sha256:5d175124…` in both; its witness differs.

The two texts.
[Q41](../spec-questions.md#q41-members-in-a-claim): "A type's claim
therefore changes when a member or a case is added, removed, or renamed, or
when a member's signature, access, or default changes". Chapter 05: a
`members` entry is `{name: Str kind: Atom access: Atom signature: G}`,
which has no default. The tool follows the chapter. The review does not
decide whether the owner's claim holds a member's default.

### RI-12

**A module has no claim and no witness, and an `impl` block has no record
a query states.** Class `specification`, severity minor.

Probe. Any library project above:

```text
vibra --format json --workspace TREE query @workspace --expand declarations
```

Observed. The record of kind `@module` has `facts: null`. A tree with an
`impl` block lists no record for the block or for its members, so the
witness record chapter 05 gives the block cannot be read.

The texts. Chapter 05: "Each declaration has two further hashes". Chapter
02: "The declaration kinds are `@module`, `@type`, `@interface`, `@case`,
`@fn`, `@proc`, `@value`, `@test`, and `@associatedType`." Q3 gives no
claim for a module, and `claim_of` in
`crates/vibra-workspace/src/identity/claim.rs` omits one with "the chapters
fix no claim of a declaration of kind". Chapter 05: "An `impl` block is a
declaration and has a record of its own". Chapter 02: "An `impl` block is
no declaration, but it has an identity hashed the same way".

Recorded. The report of step 08 lists the module as its question S7 ("05
lists no claim for a module, so none is built"), and the report of step 13
lists the `impl` block as its second question ("The chapter … does not say
that a block has a witness").

### RI-13

**A claim that exists beside a body error cannot be read from a query.**
Class `specification`, severity minor.

Probe. The library project with this module:

```vibra
fn ok returns n: I32 visibility @public do return 1i32 endfn

fn broken returns n: I32 visibility @public do return "x" endfn

fn caller returns n: I32 visibility @public do return broken() endfn
```

```text
vibra --format json --workspace TREE query @workspace --expand declarations
vibra --format json --workspace TREE edit replace @app.main.broken TEXT
```

`TEXT` is the second function with `@private` in place of `@public`, as a
string literal.

Observed. The query gives `ok` both identities and gives `broken` and
`caller` `facts: null`. The plan states a `@claim` record for `broken`
with both sides decided, `before` `sha256:84056620…` and `after`
`sha256:87136680…`: the claim exists, as the chapter says. A snapshot with
a name error states the whole `declarations` expansion unavailable.

The two texts. Chapter 05: "a claim has none when the checker recovered
from an error in the declaration's header, in a member's header, or in a
declaration its signature needs, and a witness has none when it recovered
from an error in a member's body or a dependency has no witness". Chapter
05, the declaration record: "`facts` (optional, absent when not
established)" with "`claimIdentity` (`Str`, required); `witnessIdentity`
(`Str`, required)". A declaration with a claim and no witness has, by the
second, no place to state the claim.

Recorded. The report of step 32c states the behaviour as an expectation it
corrected ("`bad` has a claim and no witness, so its `facts` are null").

### RI-14

**An ill-formed digest given to `--expect-approval` or
`--expect-revision`.** Class `specification`, severity minor.

Probe. `base`:

```text
vibra --format json --workspace base check --expect-approval 586a4b19
vibra --format json --workspace base check --expect-approval ""
vibra --format json --workspace TREE fmt src/gate/main.vib --write --expect-revision 7a2f
```

Observed. The first two: `@project.staleApproval`, exit 1. The third:
`@tool.stalePlan`, exit 1, nothing written. The same holds for a digest in
upper case and for one without `sha256:`.

The texts. Chapter 05 gives the operand `DIGEST` the meaning "`sha256:` and
64 lower-case hexadecimal digits". It says of a `TARGET` "that is not an
atom" that "the result is `@command.invalidInput`, with no diagnostic", and
says nothing of an operand that is not a digest. The tool
compares the operand as text (`crates/vibra-cli/src/args.rs` does not
validate it). The review does not decide whether an operand that can equal
no identity is invalid input.
