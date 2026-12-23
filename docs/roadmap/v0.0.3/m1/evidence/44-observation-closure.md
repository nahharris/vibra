# Step 44 observation closure

[X3-18](../../../nexus/plan-v0.0.3.md) · [Guide](../steps/44.md)

The selected result type passes the same structural `Encodable` check as
`eval`. The command result `@command.invalidInput` is outside the diagnostic
registry. `V2-TOOL-interpret-record-refused` expects a refuted request.
The host test selects the other root of that source successfully.

For a returned value, the runner resolves the held descriptors and checks
the kind of each opaque leaf. It still validates subsequent siblings. The
existing tree and frame carry only the sealed kind. No ABI or frame change.

In [expression_root.rs](../../../../../crates/vibra-conformance/tests/it/expression_root.rs),
`hidden_values_fail_observation_on_both_executors` checks the interpreter,
stepper and linked Windows harness, the latter two at both quotas. The
`V2-TOOL-interpret-` cases `unshowable`, `hidden-functions` and `hidden-plan`
require the root diagnostic alone. `unshowable-shown` still returns a
document. The held U8 round trip decodes the observed document at `Any`.

A pure expression root cannot acquire authority. A hand-built frame tests
the grant kind under a held list and a wrong-kind sibling. The interpreter
test in [test_root.rs](../../../../../crates/vibra-conformance/tests/it/test_root.rs)
uses a real test world as the grant. Running such test worlds on the native
harness belongs to [46](../steps/46.md). Linux and macOS execution remain
with M2.

Run `cargo test --locked --offline -p vibra-conformance --all-features`
after building both [archives](../../handoff.md#verification-and-handback).
