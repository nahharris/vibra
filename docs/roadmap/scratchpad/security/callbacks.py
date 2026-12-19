"""Two-run examples for lifty.md. Fixed source A, observer B, one secret bit."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Case:
    name: str
    # Trusted summaries for this thought experiment, not inferred from Python.
    # Each write gives its audience and whether it runs on a set bit only.
    writes: tuple = ()
    result: str = "sealed"
    shared_last_slot: bool = False

    def observe(self, bit):
        events = []
        remaining = 1
        for audience, conditional in self.writes:
            if conditional and not bit:
                continue
            if "B" in audience:
                events.append("constant write")
            if self.shared_last_slot:
                remaining -= 1
        if self.result == "plain":
            events.append(bit)
        if self.result == "plan":
            events.append(("B awaits later", bit))
        if self.shared_last_slot:
            events.append(("B can write later", remaining > 0))
        return events

    def admit(self):
        return (self.result == "sealed" and not self.shared_last_slot
                and all("B" not in audience for audience, _ in self.writes))


cases = [
    (Case("protected result"), True, False),
    (Case("private A write", (("A", True),)), True, False),
    (Case("captured B writer", (("B", True),)), False, True),
    (Case("A writer with shared trace", (("AB", True),)), False, True),
    (Case("plain Boolean", result="plain"), False, True),
    (Case("escaped plan", result="plan"), False, True),
    (Case("shared quota", (("A", True),), shared_last_slot=True), False, True),
    (Case("unconditional public marker", (("AB", False),)), False, False),
]

if __name__ == "__main__":
    for case, allowed, leaks in cases:
        pair = case.observe(False), case.observe(True)
        differs = pair[0] != pair[1]
        if (case.admit(), differs) != (allowed, leaks) or (allowed and differs):
            raise AssertionError((case, pair))
        print(case.name, "admit" if allowed else "reject", pair)
