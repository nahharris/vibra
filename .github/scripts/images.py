"""Hosted metadata reports for the same raw outputs as reproduce.py."""

import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def report(*args):
    result = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True,
                            env={**os.environ, "LC_ALL": "C"}, timeout=60, check=False)
    text = (result.stdout + result.stderr).decode("utf-8", errors="replace")
    require(result.returncode == 0, f"{args} failed: {text}")
    return text


def linux_inputs():
    """Observe the pinned driver's search results before each clean build."""
    search = "/usr/bin:/bin"
    driver = "/usr/bin/cc"

    def query(option):
        return subprocess.run(
            [driver, option], env={"PATH": search, "LC_ALL": "C"},
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
            check=True, timeout=30, text=True,
        ).stdout.strip()

    root = query("-print-sysroot")
    require(root in ("", "/"), f"unexpected Linux sysroot {root!r}")
    linker = shutil.which(query("-print-prog-name=ld"), path=search)
    require(linker and Path(linker).samefile("/usr/bin/ld"), f"unexpected linker {linker}")
    target = query("-dumpmachine")
    require(re.fullmatch(r"x86_64-(?:[^-]+-)?linux-gnu", target), target)
    print(f"CC sysroot {root or '(host default)'} target {target}")
    rows = []
    files = ["Scrt1.o", "crti.o", "crtn.o", "libc.so", "libgcc_s.so"]
    for candidate in [driver, linker, *(query("-print-file-name=" + name) for name in files)]:
        path = Path(candidate)
        require(path.is_absolute() and path.is_file(), f"unresolved input {candidate}")
        resolved = path.resolve(strict=True)
        identity = hashlib.sha256(resolved.read_bytes()).hexdigest()
        print(f"CC input {candidate} => {resolved} sha256:{identity}", flush=True)
        rows.append((candidate, resolved, identity))
    return root, target, rows


def linux_link_order(manifest):
    """Check the recorded driver arguments separately from loader dependencies."""
    versions = (' sdk: "glibc 2.43" compiler: "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0"'
                ' linker: "GNU ld (GNU Binutils for Ubuntu) 2.46"')
    # The native-static-libs list observed in the M2 Linux process gate.
    libraries = ["-lgcc_s", "-lutil", "-lrt", "-lpthread", "-lm", "-ldl", "-lc"]
    expected = " ".join(f'{{kind: @library argument: "{arg}"}}' for arg in libraries)
    prefix = (r' options: \["-m64" "-pie"\] inputs: \['
              r'\{kind: @object digest: "sha256:[0-9a-f]{64}"\} '
              r'\{kind: @archive profile: @system digest: "sha256:[0-9a-f]{64}"\} ')
    ordered = re.escape(versions) + prefix + re.escape(expected) + r"\]"
    require(len(re.findall(ordered, manifest)) == 1,
            "unexpected Linux tool versions, options or link input order")
    print("Linux driver order: -m64 -pie object system-archive", *libraries, flush=True)


def elf(path):
    info = report("/usr/bin/readelf", "--wide", "--file-header", "--notes", "--dynamic", path)
    print(info, flush=True)
    require("ELF64" in info and "X86-64" in info and "DYN " in info, "unexpected ELF header")
    require("(RPATH)" not in info and "(RUNPATH)" not in info, "embedded library search path")
    ids = re.findall(r"Build ID: ([0-9a-f]+)", info)
    require(len(ids) == 1, f"expected a single ELF build ID, got {ids}")
    libraries = re.findall(r"\(NEEDED\).*?\[(.+?)\]", info)
    require({"libgcc_s.so.1", "libc.so.6"}.issubset(libraries)
            and all("/" not in name for name in libraries), libraries)
    print(f"ELF build IDs {ids} ordered libraries {libraries}")
    return ids, libraries
