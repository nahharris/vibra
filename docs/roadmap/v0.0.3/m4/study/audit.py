"""Post-collection corrections and sensitivity analyses, separate from grade.py."""
from grade import ROOT, GOLD, ORDERS, grade, controls


def audit():
    controls()
    scores = {}
    for m, cards in ORDERS.items():
        for k in cards:
            path = ROOT / "raw" / f"{m}-{k}.txt"
            missing = ROOT / "missing" / path.name
            assert path.exists() != missing.exists()
            if missing.exists():
                continue
            text = path.read_text(encoding="utf8")
            frozen = grade(k, text)
            if k == "D":
                old = GOLD[k][5]
                try:
                    GOLD[k][5] = old.replace("8] sizes", "8], sizes")
                    fixed = grade(k, text)
                finally:
                    GOLD[k][5] = old
                assert fixed[:5] + fixed[6:] == frozen[:5] + frozen[6:]
                print(m, "D6", frozen[5], "->", fixed[5])
                scores[m, k] = fixed
            else:
                scores[m, k] = frozen

    models = [m for m in ORDERS if all((m, k) in scores for k in "ABCD")]
    for k in "ABCD":
        rows = [scores[m, k] for m in models]
        print(k, "fixed", [sum(r) for r in rows],
              "without 3", sum(sum(r) - r[2] for r in rows),
              "arithmetic generation", [sum(r[:2]) for r in rows],
              "arithmetic reading", [r[9] for r in rows])
    assert GOLD["D"][5].count(",") == 3


if __name__ == "__main__":
    audit()
