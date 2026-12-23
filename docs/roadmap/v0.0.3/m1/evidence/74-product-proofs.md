# Step 74 — Product proofs by branch

M1 / X3-11 on `m1/74-product-proofs`. Base and fetched integration tip
`0e2a55eb` include step 15 (`8d6fdb4b`). The merge of
`origin/v0.0.3/m1` reported up to date. Tested commit
`149e1bc0d3a68fb20a9bc83961757dfd07bbdbf4`. [Guide](../steps/74.md)
and [raw logs](74-logs.zip).

## Contract and probes

The owner ruling of 2026-12-19 clarifies [GUARD-4](../../../../spec/02-type-system.md#bare-guards).
A construction contributes the structural tuple of its operands in position
order or the structural record of its named operands in canonical field order.
The checker uses that representation for both goals and invariant facts.
It sorts structural record terms after reading operands. Evaluation and
declared storage order stay unchanged. No new rule, diagnostic, schema,
ABI, capability key or runtime instruction is required.

The fixtures were registered at `d7f1f94e` and the executable predicate
was refined at `8e82109e` before the sweep. All IDs below start with
`V2-CONTRACT-where-bare-`.

- `record-branch` declares low before high and tests high before low.
  The true branch constructs the range from the same values and returns
  its low field, 1u8.
- `tuple-branch` constructs the pair in the tested order and returns
  its second item, 2u8.
- `record-wrong-predicate` expects `@contract.unproved` at error level
  on bytes 264..287, related to 5..10. A valid predicate follows the site.
  The existing `record-unproved` covers construction outside the branch.
- In vibra-lower, `product_branch_proofs_leave_only_the_written_test`
  failed with ContractUnproved before the change. It checks both record
  orders, the existing unfolded comparison rule and swapped operand
  rejection. The instructions and entered functions agree with the same
  source without the invariant. The explicit branch still tests its
  predicate. Construction adds no call.
- In vibra-conformance, `product_branch_proofs_match_on_both_executors`
  formats twice, rechecks, and compares interpreter, stepper and linked
  Windows execution. The two native paths run at quota one and unbounded.

The original `Ordered.lessOrEqual` repro checks. Its explicit runtime
call still hits the existing `non-static contract call` refusal.
The executable probes express the same ordering by matching
`Ordered.compare` against `Ordering.greater()`. This keeps the check
within the existing native slice. No lowering change was made.

## Verification

Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb), LLVM 22.1.2.
Bridge SHA-256 values follow.

- System `EBDA39A3393DD19F0312F970270FCA35F2089F2A94A26061A60E8E4E189922EB`
- Harness `EEB5FA77A3E69543CAB43408D9B366FCB12D265B36C382E79200C37D60D4E4D9`

Workspace 3,850 passed, 0 failed, 6 ignored across 46 result lines.
Focused counts were 48 build, 42 differential, 28 coverage, 46 boundary
and one product root test covering both cases. Rustdoc ran with
`RUSTDOCFLAGS=-D warnings`. The final commands and exit codes follow.

~~~text
system 0 cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
harness 0 cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
roots3 0 cargo test --locked --offline -p vibra-conformance --all-features product_branch_proofs
build 0 cargo test --locked --offline -p vibra-build --all-features
differential 0 cargo test --locked --offline -p vibra-conformance --all-features differential
coverage 0 cargo test --locked --offline -p vibra-conformance --all-features coverage
workspace 0 cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast
fmt 0 cargo fmt --all --check
clippy 0 cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
linux 0 cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
doc 0 cargo doc --locked --offline --workspace --no-deps --all-features
boundary 0 cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::
corpus 0 cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
git diff --check 0e2a55eb (exit 0)
~~~

Corpus 1,812 passed, 0 failed, 0 unknown, 0 unavailable. Interpreter
414 matched, 0 unavailable. Stepper and Windows each had 164 matched,
250 unavailable, 0 pending and 0 failed. The runner excludes workspaceRun
diagnostics from native comparison.

Stepper and Windows each moved from 162 of 412 matched to 164 of 414.
The same 250 cases remain pending per column. Both new Linux and macOS
cells per case await M2. The 425 capability rows remain unchanged
(200 M1, 224 M2, one M3). No first difference among measured cells.

Review and CI await the integrator. No step PR, push or integration merge.
The landed row is conditional on integration. Step 75 had not landed at
the verification merge. Its migration should name `@app.main.main` for
both new interpret fixtures. No unresolved proof contract or new blocker.

The preliminary lower test first failed on the missing proof (red.log),
then on the unsupported explicit default member (green.log). The revised
test passed (lower.log). Two preliminary Cargo root builds encountered
a Windows executable lock (roots.log and roots2.log). The stale pre-fix
corpus run was stopped without a verdict to release its own executable.
The final Cargo root test and full corpus both passed.
