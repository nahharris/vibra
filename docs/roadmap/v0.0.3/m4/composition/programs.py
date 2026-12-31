"""Score whole source modules and DATA independently, ignoring layout."""
from difflib import SequenceMatcher
import re
import sys
from signals import MODELS, ROOT, tokens

SECTIONS = ("CORE", "IO", "UTIL", "DATA")


def split(text):
    parts = re.split(r"(?m)^[ \t]*(CORE|IO|UTIL|DATA)[ \t]*$", text)
    result = {}
    for key, body in zip(parts[1::2], parts[2::2]):
        result[key] = tokens(body) if key not in result else []
    return result


def score(ref, text):
    parts = split(text)
    return [int(ref[k] == parts.get(k)) for k in SECTIONS]


def main():
    target = (ROOT / "reference.txt").read_text(encoding="utf8")
    ref = split(target)
    assert all(ref[k] for k in SECTIONS)
    assert sum(score(ref, target)) == 4
    assert score(ref, target.replace("endcase", "", 1)) == [0, 1, 1, 1]
    assert score(ref, target.replace("out s", "s out") + "\nDATA\n{}") == [1, 0, 1, 0]
    assert score(ref, target[:target.index("UTIL")] + target[target.index("DATA"):]) == [1, 1, 0, 1]
    assert score(ref, target.replace("23i32", "22i32")) == [1, 1, 1, 0]
    for model in MODELS:
        for level in "FML":
            name = f"{model}-{level}"
            path = ROOT / "raw" / f"{name}.txt"
            if not path.exists():
                print(name, "missing")
                continue
            reply = path.read_text(encoding="utf8")
            r = score(ref, reply)
            print(name, *r, "sources", sum(r[:3]), "all", int(all(r)))
            if "--diff" in sys.argv:
                parts = split(reply)
                for key in SECTIONS:
                    a, b = ref[key], parts.get(key, [])
                    for op, i, j, u, v in SequenceMatcher(None, a, b, autojunk=False).get_opcodes():
                        if op != "equal":
                            print(key, i, " ".join(a[i:j])[:100], "=>", " ".join(b[u:v])[:100])


if __name__ == "__main__":
    main()
