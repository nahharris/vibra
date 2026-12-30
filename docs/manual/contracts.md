# Contracts and invariants

Use `requires` for a condition on inputs, `ensures` for a condition on the returned value, and `invariant` for a type’s representation invariant. The result name in the signature is visible to `ensures`.

A guard without `else` must be discharged by the checker. A call establishes the callee’s `requires`, a return establishes `ensures`, and construction establishes `invariant`. If a condition is refuted or unproved, the checker reports a diagnostic. The executable has no fallback check for a bare guard. A construction under a proved bare `invariant` runs as one of the same type without it: each argument is evaluated once, in written order, and the predicate is never called.

For a declared record or tuple, test the predicate on the structural value made from the same operands. For example, if `Range` declares `invariant ordered`, the true branch of `if (ordered {high = hi low = lo})` can construct `(Range low = lo high = hi)`. Record fields match by name and tuple items by position. The branch calls the predicate once. Construction adds no second call.

The proof rules cover a small fragment. They include constant facts, a type’s invariant, a matching branch fact, substitution, conjunction, simple integer comparisons, and an established postcondition. In the inventory example, the `Percent` wrapper requires `inBounds`. The function `toPercent` tests that predicate on the same input before constructing the wrapper. Reuse the condition in the branch when it supplies the fact the checker needs. [Inventory example](../../crates/vibra-cli/reference/examples/inventory.vib)

In the true branch, `(inBounds raw)` establishes the condition needed to
construct `(Percent raw)`. The other branch returns absence.

```vibra
type Percent = I32
  invariant inBounds
  visibility @public
endtype

fn inBounds {value: I32} ok: Bool
  do
    return (
      Bool.and
      (Ordered.greaterOrEqual value 0i32)
      (Ordered.lessOrEqual value 100i32)
    )
endfn

fn toPercent {raw: I32} made: (Option Percent)
  visibility @public
  do
    if (inBounds raw) do return (Option.some value = (Percent raw)) endif
    return (Option.none)
endfn
```

## Choose a failure value

When an invalid input is part of normal program behavior, give the guard an `else`. A false `requires` returns its consequence before the body runs. A false `ensures` replaces the body’s result. A `invariant … else … endinvariant` constructor returns a `Result` with the declared constant error on failure. Match or propagate that error like any other `Result`. For wrappers, tuples and records, the predicate sees the raw representation once. Only the success arm can bind the constructed value. See the [three constructor examples](../../conformance/cases/CONTRACT/V2-CONTRACT-where-else-products/main.vib).

With `Item` from the language chapter, this function returns a typed
error when the threshold is zero.

```vibra
type Stock = enum {empty: {} low: {remaining: U64} plenty: {}}
  visibility @public
endtype

type StockError = enum {noThreshold: {}}
  visibility @public
endtype

fn level {item: Item threshold: U64} stock: (Result Stock StockError)
  requires (Ordered.greater threshold 0u64)
    else (Result.err error = (StockError.noThreshold))
  endrequires
  visibility @public
  do
    let (Item name = _ count = count) = item
    if (Equatable.equal count 0u64) do return (Result.ok value = (Stock.empty)) endif
    if (Ordered.less count threshold) do
      return (Result.ok value = (Stock.low remaining = count))
    endif
    return (Result.ok value = (Stock.plenty))
endfn
```

The inventory function `level` takes a threshold. It returns `(StockError.noThreshold)` through its `Result` when the threshold is zero. Tests can assert the returned error as well as the valid cases. For a bare guard, use `vibra check` to see the rejected obligation and, when scripting, `vibra --format json check` to inspect its structured output.

Copying a value or taking it apart in a pattern preserves the guarantee. Calling the constructor again checks the new arguments, even inside a conversion. A constructor with an `else` still returns a `Result` when you know it will succeed, so you cannot use it as a labelled default. See [rebuilding a record](../../conformance/cases/CONTRACT/V2-CONTRACT-ingress-reuse/main.vib).

Guard predicates use a restricted pure expression fragment. A callable with a bare `requires` can be used as a function value only where the parameter types prove that condition. Check the exact guard and conversion rules before making a guarded callable part of an interface. [Type system](../spec/02-type-system.md), [contract evidence](../roadmap/v0.0.2/m1/exit.md#contract-evidence)
