"""Finite thought experiment. No credentials, I/O providers or Vibra runtime."""

from itertools import product


def explore():
    # The plan was allowed for A when built. Both targets can be in scope.
    # Each execution observes a fresh snapshot. 'current' includes expiry.
    counts = dict(cached=0, unbound=0, bound=0)
    states = list(product(("A", "B"), (False, True), (False, True)))
    runs = 0
    for scope in (set(), {"A"}, {"B"}, {"A", "B"}):
        for history in product(states, repeat=2):
            runs += 1
            for target, current, still_allowed in history:
                # Oracle: only A, still in scope, with both checks passing.
                expected = target == "A" and "A" in scope and current and still_allowed
                cached = target in scope
                unbound = cached and current and still_allowed  # checks A, uses target
                bound = unbound and target == "A"
                for name, actual in zip(counts, (cached, unbound, bound)):
                    if actual and not expected:
                        counts[name] += 1
                    if expected and not actual:
                        raise AssertionError((name, scope, history))
    if counts["bound"] or not counts["cached"] or not counts["unbound"]:
        raise AssertionError(counts)
    print(runs, "histories,", runs * 2, "uses, unsafe uses", counts)


if __name__ == "__main__":
    explore()
