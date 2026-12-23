# Step 78 evidence: Admission before input

Step of v0.0.3 M1, [guide 78](../steps/78.md), package X3-18. The current
behavior is in [Admission before input](../admission.md#admission-before-input).

| Field | Value |
| --- | --- |
| Integration base | `origin/v0.0.3/m1` at `cf596384`, unmoved at verification |
| Branch | `m1/78-admission-before-input` |
| Tested commit | `faccf3fe716f43cdc2dcc518f763d2359c5430a2`; this evidence follows |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Boundary | ABI 27, root frame v4, unchanged |
| Archives (SHA-256) | system `353BA4B353612045F864A8C6ACED2073CAE93AA710D47C63640E7EEAF656B997`, harness `DA2393791A3AFAAC811F2BD652D6A02C2F79FA7DEDE9246F9DE0BDEC949DB4AC` |

## Acceptance

Tests are in `crates/vibra-nexus-bridge/tests/it`. The first two failed
before the change, with status 1000 for the runtime ABI fact.

| Behavior | Test |
| --- | --- |
| The rows of 65's matrix on both roots, both quotas: one diagnostic for empty, valid and malformed input, which stays unread | `root::harness::admission_matrix` |
| Every fact of an entry, the same way | `launch::harness::a_refused_program_reads_no_input` |
| An admitted root with a malformed input ends 1000 with its input fault, both quotas | `root::harness::an_admitted_root_still_reports_a_malformed_input` |
| An admitted entry with a malformed input ends 1000, quota one | `launch::harness::the_harnesss_own_failure_is_no_ending_of_a_program` |

These run the launcher in process. No stale executable was linked and run.

## Commands

| Command | Exit |
| --- | --- |
| `affected.ps1`: both archives, test, corpus, fmt, clippy | 0 each |
| Linux clippy, workspace, all targets and features, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps --all-features`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `check-table.ps1`, `git diff --check` | 0 |

Host tests of the four affected crates: 555 passed, 0 failed, 1 ignored.
Corpus, all observed afresh: 1,915 passed, 0 failed, 0 unknown, 0
unavailable. Interpreter 513 matched. Stepper and native 512 matched and
1 unavailable each. 0 pending, no first difference. [Raw logs](78-logs.zip).
Linux and macOS execution belong to CI and M2.
