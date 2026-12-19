# Step 18 match

The [step guide](../steps/18.md) covers `match` under X3-12: wildcard,
binding, tuple, record, case and wrapper patterns. Literal, constant and list
patterns stay with [63](../steps/63.md). Branch `m1/18-match`.

## Expected behavior and probes

- [Patterns](../../../../spec/01-source-language.md#patterns),
  [Coverage](../../../../spec/02-type-system.md#coverage) and
  [Evaluation](../../../../spec/06-runtime.md#evaluation): the subject is
  evaluated once, the arms are tried in order, and only the first arm whose
  pattern matches runs. The checker refuses a `match` that does not cover its
  subject, so no valid program reaches the end of the arms.
- Lowering. The walk names every arm's pattern before emission, a later arm
  and a dead body included, and adds `other pattern` once for each arm whose
  pattern does not lower. `Expr::Match` joins the slice; `one-arm
  irrefutable match` keeps its own name and path. A `match` of several arms
  evaluates its subject into a slot of its own. Each arm tests tags before it
  reads cells, through `layout::pattern_parts`, which now projects tuple and
  record patterns too. A failed test branches to a block of that arm alone,
  which drops the arm's reads and scratch and tries the next arm on the same
  subject. Bindings are moved out only on the edge where every test held.
  Bodies that fall through jump to one join, allocated when the first does.
  The block the last arm's tests fail to ends in `Trap
  InvalidCheckedProgram` at the `match`: an exhausted subject is a defect,
  never a value. No instruction, terminator, ABI or frame version is new.
- Host tests in `crates/vibra-lower/tests/it/matches.rs`, each against the
  interpreter and on the stepper at quota one and unbounded, with nothing live
  after the run: `a_later_arm_reads_the_payload_an_earlier_nested_test_rejected`
  (also overlapping arms), `a_failed_arm_releases_what_it_read` (a `Str` read
  for a binding before a nested test fails), `the_subject_is_evaluated_once`,
  `products_and_bool_cases_are_tested`, `bodies_join_where_they_complete`
  (all bodies leave, some leave, nested match, statement),
  `an_exhausted_subject_is_a_defect_never_a_value`,
  `a_non_exhaustive_match_is_refused_by_the_checker`
  (`@pattern.nonExhaustive`) and
  `literal_constant_and_list_patterns_are_refused_by_name` (first arm, later
  arm, dead body).
- Red check: without the drops of a failed arm, five of these tests fail at
  verification of the lowered program. Restored from git and touched before
  the final runs.
- Conformance cases written from the spec, each a root of type `U8` whose
  unselected bodies recurse without end:
  `V2-TYPE-CONTROL-match-later-arm`, `-match-first-arm`,
  `-match-product-arms`, `-match-declared-products`, `-match-bool-case`.
  `selected_arms_match_on_both_executors` formats each twice, rechecks it and
  judges it on the interpreter, the stepper and linked Windows code.

## Inventory

`form Expr::Match` is supported on Windows; its owner passes to v0.0.3-m2.
`other pattern` stays a gap of v0.0.3-m1 (63, 19).

Stepper and Windows each move from 44/374 at the integration base to 60/379
matched at the merged head: the five new cases, ten cases whose only gap was
`Expr::Match`, and `V2-TYPE-INTERFACE-assoc-once`, which needed step 11's
wrappers as well:

- `V2-GRANT-env-name-denied`
- `V2-RUNTIME-relative-path-invalid-path`
- `V2-RUNTIME-relative-path-names`
- `V2-RUNTIME-run-denied-by-recipe-policy`
- `V2-RUNTIME-run-fresh-world`
- `V2-RUNTIME-run-optional-absent`
- `V2-RUNTIME-run-recipe-limit`
- `V2-TYPE-GENERIC-bound-expected-only-satisfied`
- `V2-TYPE-INTERFACE-bool-eager`
- `V2-TYPE-INTERFACE-expected-positional-destination`

The seven cases the guide names stay pending: `match-record-omitted` and
`written-never-binds` wait for integer literals (04) alone;
`constant-construction-err-matched` and `-ok` also have I32 literals and
literal patterns; `requires-else-false` and `-true` also have defaults;
`try-result` also has `try` and `i32.add`. Linux and macOS are unchanged.

## Local verification

Tested head `f16304768b3da01ff0250d1dae13b44d1786e004`, a merge of
`origin/v0.0.3/m1` at `06eff52f`. Windows x86_64-pc-windows-msvc, rustc
1.96.1 (31fca3adb). Logs and exit codes in [18-logs.zip](18-logs.zip).

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 |
