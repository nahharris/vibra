# Step 79 evidence: Frame bounds on borrowed lists

Step of v0.0.3 M1, [guide 79](../steps/79.md). The rule and the closed
finding are in the [verifier audit](../verifier-audit.md#findings).

| Field | Value |
| --- | --- |
| Integration base | `origin/v0.0.3/m1` at `da1f0dc5`, unmoved when verification began |
| Branch | `m1/79-frame-bounds` |
| Tested commit | `efc53078fccffbc3d71357dfd8cbb798ab908034`; this evidence follows |
| Target | `x86_64-pc-windows-msvc`, Rust 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Boundary | ABI 27, root frame v4, unchanged |
| Archives (SHA-256) | system `46BFBBC1AEB94E8CBCE9DF2F321776F24B1B4E65F4476E59AA40A88A009B5188`, harness `E1A1346D8BE42A7EF11B083EBFA6C7693CCC3698C9FE2D20C3041AB3C4B6ABA9` |

## Acceptance

Tests are in `crates/vibra-exec/tests/it`. The first two failed before the
change because `verify` accepted a probe.

| Behavior | Test |
| --- | --- |
| Instantiate, Select, TestWorld and each slice row, three operands on two slots: FrameTooSmall in the block of the instruction; accepted with three slots | `inst_kinds::every_borrowed_operand_list_is_bounded_by_the_frame` |
| A witness for every pair of `RULES`, the four new ones included | `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule` |
| The mutated intrinsic reaches FrameTooSmall; the mutator now also grows a list past the frame | `fuzz::verify_never_panics_on_a_mutated_intrinsic` |

A verifier error names a function and a block, not an instruction. Each
probe ends its block with the faulty instruction or terminator.

## Commands

| Command | Exit |
| --- | --- |
| `affected.ps1`: both archives, test, corpus, fmt, clippy | 0 each |
| Linux clippy, workspace, all targets and features, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps --all-features`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `check-table.ps1`, `git diff --check` | 0 |

Host tests of the seven affected crates: 966 passed, 0 failed, 1 ignored.
Corpus, all observed afresh: 1,915 passed, 0 failed, 0 unknown, 0
unavailable. Interpreter 513 matched. Stepper and native 512 matched and
1 unavailable each. 0 pending, no first difference. [Raw logs](79-logs.zip).
Linux and macOS execution belong to CI and M2.
