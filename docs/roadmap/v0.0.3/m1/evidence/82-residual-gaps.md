# Step 82 evidence: Residual gaps

Step of v0.0.3 M1, [guide 82](../steps/82.md). No row of
`conformance/native-gaps.tsv` carries `v0.0.3-m1`.

## Source programs that reached a refusal

Each is supported now, on the stepper and on Windows.

| Program | Refusal | Lowering | Case |
| --- | --- | --- | --- |
| A nonempty dict as a labelled default | `other literal` | The constant is the list of its entries as pairs, in key order (`constant_pieces` in layout.rs) | `V2-SRC-CALLS-default-dict` |
| A call through an interface value of an interface nothing implements | `non-static contract call` | The written operands, then a trap: no value holds one (`vacant` in select.rs) | `V2-TYPE-INTERFACE-value-nothing-implements` |
| The same call on a bounded type parameter, reached from a default member | `non-static contract call` | The same | `V2-TYPE-INTERFACE-bound-nothing-implements` |
| An omitted label of a call on `TestWorld` where a package models it | `non-static contract call` | On the grant's side, the default the interface binds, which an implementation's must equal | `V2-GRANT-test-modelled-world` |
| A `match` whose subject is a function or a closure | none: a defect, `unsupported pattern` | `subject_type` in layout.rs is total | `V2-SRC-EXPR-match-function-subject` |

## Retired forms

`DEFENSIVE` in coverage/gaps.rs lists every form of `form::REFUSED` with its
constructed witness.
`every_refused_form_is_constructed_and_reached_by_no_case` holds the two lists
equal, each witness to a test that exists, each form to no row, and every
executable case to a matched Windows cell that uses no form without a row.

| Form | Why no checked source has one | Witness |
| --- | --- | --- |
| `other literal` | The checker's `fold` yields literals, widened atoms, constant module values and constructions, never an interface value, function or closure, and no construction of a type with `where … else`. Every other value has a constant layout. | `the_refusal_is_the_first_form` (an interface value), `a_refused_form_is_unavailable_and_emits_nothing` (a type with a consequence) |
| `other pattern` | The checker rejects a constant pattern of a float, `Void`, a dict or a callable. Every other pattern kind expands to leaves with an equality row. | `atk_native_refused_before_lowering` (`Void`), `slice_irrefutable_let_is_a_one_arm_match_distinguished_from_multi_arm_match` (an interface value) |
| `other dict key` | A key's type implements `Ordered` by a declared row, whose key names every binder, or by a structural row, which always exists. | `first_forms_and_refusals` (a library without `Ordered`) |
| `non-static contract call` | An `impl` declares no parameters of its own, so its key names every binder and each entry constructs its activation. A call without a row never runs. The checker admits no call through an interface value of a member without a receiver slot. | `a_binder_inside_a_choice_refuses_the_contract_call` |

## Retired suites

| Old test | Successor |
| --- | --- |
| `a_module_function_used_as_a_value_is_called_through_its_wrapper` | `a_module_function_as_a_value_is_called_through_its_wrapper` |
| `a_closure_reads_its_captures_and_its_parameters` | `a_closure_reads_its_captures_and_its_parameters_on_each_call`, ported here |

## Verification

| Field | Value |
| --- | --- |
| Integration base | `origin/v0.0.3/m1` at `96889040`, merged as `b6f540d6` (an earlier base, `7ad59c8e`, as `64ce3819`) |
| Branch | `m1/82-residual-gaps` |
| Tested commit | `b6f540d6719b76c185b14ce5dc625ad6ae861848`; only this file and the logs follow |
| Target | `x86_64-pc-windows-msvc`, Rust 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Boundary | ABI 28, of step 80; this step changes none |
| Archives (SHA-256) | system `3F2C169CE226FF99EB7EA8FE293C105F4D1F906340BEC3D2492EF7500C2AE942`, harness `9E55DFE7D3085F995D05417BB8B890C110C4DDEF4AF742E20502CFF9203D9365` |

| Command | Exit |
| --- | --- |
| The commands of `affected.ps1` over the crates it selects from `7ad59c8e`: both archives, test, corpus, fmt, clippy | 0 each |
| Linux clippy, workspace, all targets and features, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps --all-features`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `check-table.ps1`, `git diff --check` | 0 |

The script itself was not run: a wrapper, `split.ps1` in the logs, took its
crate selection and ran the 31 test binaries `cargo test --no-run` built
directly, three at a time, beside the corpus runner and the lints.

Host tests of the fourteen affected crates: 3,423 passed, 0 failed, 5 ignored.
Corpus, all observed afresh: 1,929 passed, 0 failed, 0 unknown, 0
unavailable. Interpreter, stepper and native: 527 matched each, 0 pending, 0
unavailable, the stepper and native code at a quota of one and unbounded. No
first difference. [Raw logs](82-logs.zip). Linux and macOS execution belong to
CI and M2.
