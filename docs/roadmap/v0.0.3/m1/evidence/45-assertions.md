# Step 45 assertions

[Guide](../steps/45.md) · [Spec](../../../../spec/06-runtime.md#assertion-operations)

`assert.equal` lowers at every encodable type. `other equality` is in
the slice and `UnobservedEquality` is gone. At a closed type the native
check is structural tree equality, which is canonical-encoding equality
for every kind. Tree equality walks NaN as the canonical NaN, keeps
`-0.0` and `0.0` apart, holds dict entries in key order, and reads a type
as its table index. A sealed leaf fails, as it has since step 25. At a type
the activation leaves open, each operand is first widened to an interface
value with the runtime descriptor. That uses the existing open-widening
forms, so the reader renders the failure at the held type.

The private failure record carries the type rows that the context interned
and that the operands' descriptors reach. The frame is now
`@rootFrame.v3`, raised on top of step 46's v2. The ABI is unchanged.
Host tests in
[root_data.rs](../../../../../crates/vibra-host/tests/it/root_data.rs)
reject these rows when they are out of order, when they name a later
node, or when there are no operands.

[V2-RUNTIME-assert-equal-kinds](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-assert-equal-kinds/case.toml)
compares a record, a result, zeros and NaNs, held types, a dict, bytes, a
wrapper, an atom and a generic record. It also covers an unshowable generic
operand and a held type built at run time. Its expectation comes from the
spec. Only the workspace revision was taken from the run, because it hashes
the toolchain record. The case matches on the interpreter, the stepper and
Windows.
[test_root.rs](../../../../../crates/vibra-conformance/tests/it/test_root.rs)
checks that every compared type renders. It also checks that a generic
comparison lowers to widened operands, and that unwidened or mismatched
operands are refused.

Before this step, 88 workspace test cases were refused only for their
assertion type. None is now. Before: 484 cases, with 345 matched and
139 pending on the stepper and on Windows. After: 485 cases, with 372
matched and 113 pending. Linux and macOS `assert.equal of another type`
stays a gap owned by `v0.0.3-m2`.

Run `cargo test --locked --offline -p vibra-conformance --all-features`
after building both [archives](../../handoff.md#verification-and-handback).
[45-logs.zip](45-logs.zip) holds the `affected.ps1`, Linux clippy, `cargo doc`
and corpus logs.
