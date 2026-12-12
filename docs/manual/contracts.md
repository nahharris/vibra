# Contracts and invariants

Use `requires` for a condition on inputs, `ensures` for a condition on the returned value, and `where` for a type’s representation invariant. The result name from `returns` is visible to `ensures`.

A guard without `else` must be discharged by the checker. A call establishes the callee’s `requires`, a return establishes `ensures`, and construction establishes `where`. If a condition is refuted or unproved, the checker reports a diagnostic. The executable has no fallback check for a bare guard.

The proof rules cover a small fragment. They include constant facts, a type’s invariant, a matching branch fact, substitution, conjunction, simple integer comparisons, and an established postcondition. In the inventory example, the `Percent` wrapper requires `inBounds`. The function `toPercent` tests that predicate on the same input before constructing the wrapper. Reuse the condition in the branch when it supplies the fact the checker needs. [Inventory example](../../crates/vibra-cli/reference/examples/inventory.vib)

## Choose a failure value

When an invalid input is part of normal program behavior, give the guard an `else`. A false `requires` returns its consequence before the body runs. A false `ensures` replaces the body’s result. A `where … else …` constructor returns a `Result` with the declared constant error on failure. Match or propagate that error like any other `Result`.

The inventory function `level` takes a threshold. It returns `StockError.noThreshold()` through its `Result` when the threshold is zero. Tests can assert the returned error as well as the valid cases. For a bare guard, use `vibra check` to see the rejected obligation and, when scripting, `vibra --format json check` to inspect its structured output.

Guard predicates use a restricted pure expression fragment. A callable with a bare `requires` can be used as a function value only where the parameter types prove that condition. Check the exact guard and conversion rules before making a guarded callable part of an interface. [Type system](../spec/02-type-system.md), [contract evidence](../roadmap/v0.0.2/m1/exit.md#contract-evidence)
