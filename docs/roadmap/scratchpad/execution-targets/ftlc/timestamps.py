"""Compare two start images a second apart in each arm. Run after combined.py."""
from pathlib import Path
import struct
import subprocess
import sys
import time


def fields(image):
    def u32(at):
        return struct.unpack_from("<I", image, at)[0]

    def u16(at):
        return struct.unpack_from("<H", image, at)[0]

    pe = u32(60)
    assert image[pe:pe+4] == b"PE\0\0" and u16(pe+24) == 0x20B
    offsets = [pe + 8]
    debug = pe + 24 + 112 + 6*8
    rva, size = u32(debug), u32(debug+4)
    for i in range(u16(pe+6)):
        section = pe + 24 + u16(pe+20) + i*40
        delta = rva - u32(section+12)
        if 0 <= delta < u32(section+8):
            offsets.extend(u32(section+20) + delta + k + 4 for k in range(0, size, 28))
    return offsets


def compare(x, y):
    assert len(x) == len(y) and fields(x) == fields(y)
    diffs = [i for i, (a, b) in enumerate(zip(x, y)) if a != b]
    print("timestamp fields", fields(x), "changed bytes", diffs[:20], "count", len(diffs))
    assert diffs and all(any(at <= i < at+4 for at in fields(x)) for i in diffs)


if __name__ == "__main__":
    archive, lld = sys.argv[1:]
    probe = Path("target/release/examples/combined.exe").resolve()
    for arm in ("control", "msvc", "lld"):
        images = []
        for i in range(2):
            if i:
                time.sleep(1.1)
            subprocess.run([probe, archive, lld, arm, "start"], check=True, capture_output=True)
            images.append(Path("target/ftlc-probe/test.exe").read_bytes())
        print(arm)
        compare(*images)
