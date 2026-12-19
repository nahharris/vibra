"""Compare B's successful unit calls with and without A spending first."""

from itertools import product


def capacity(parent, a, b, other, spend):
    # other is fixed usage through another alias, equal in both runs.
    after_other = max(0, parent - other)
    return min(b, max(0, after_other - min(a, spend)))


if __name__ == "__main__":
    safe = leaks = 0
    for parent, a, b, other in product(range(6), repeat=4):
        outcomes = {capacity(parent, a, b, other, spend) for spend in range(a + 1)}
        if a + b + other <= parent:
            safe += 1
            if outcomes != {b}:
                raise AssertionError((parent, a, b, other, outcomes))
        elif len(outcomes) > 1:
            leaks += 1
    print("Fully covered configurations:", safe, "distinguishable: 0")
    print("Distinguishable configurations outside coverage:", leaks)
    for config in [(2, 1, 1, 0), (1, 1, 1, 0), (2, 1, 1, 1)]:
        print(config, [capacity(*config, spend) for spend in (0, 1)])
