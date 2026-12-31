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
    versions = (' sdk = "glibc 2.43" compiler = "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0"'
                ' linker = "GNU ld (GNU Binutils for Ubuntu) 2.46"')
    # The native-static-libs list observed in the M2 Linux process gate.
    libraries = ["-lgcc_s", "-lutil", "-lrt", "-lpthread", "-lm", "-ldl", "-lc"]
    link_order(manifest, versions, ["-m64", "-pie"], libraries)


def macos_link_order(manifest):
    versions = (' sdk = "26.5" compiler = "Apple clang version 21.0.0 (clang-2100.1.1.101)"'
                ' linker = "@(#)PROGRAM:ld PROJECT:ld-1267"')
    options = ["-arch", "arm64", "-mmacosx-version-min=11.0", "-Wl,-S"]
    link_order(manifest, versions, options, ["-liconv", "-lc", "-lm"])


def link_order(manifest, versions, options, libraries):
    args = " ".join(f'"{option}"' for option in options)
    expected = " ".join(f'{{kind = @library argument = "{arg}"}}' for arg in libraries)
    prefix = re.escape(f"{versions} options = [{args}] inputs = [")
    inputs = (r'\{kind = @object digest = "sha256:[0-9a-f]{64}"\} '
              r'\{kind = @archive profile = @system digest = "sha256:[0-9a-f]{64}"\} ')
    ordered = prefix + inputs + re.escape(expected) + r"\]"
    require(len(re.findall(ordered, manifest)) == 1,
            "unexpected tool versions, options or link input order")
    print("Driver order:", *options, "object system-archive", *libraries, flush=True)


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


def mach_ranges(path, commands):
    """Label the raw ranges without editing or excluding any file bytes."""
    data = path.read_bytes()
    ranges = []

    def record(name, start, size):
        end = start + size
        require(0 <= start < end <= len(data), (name, start, size, len(data)))
        digest = hashlib.sha256(data[start:end]).hexdigest()
        print(f"Mach-O {name} [{start:#x}, {end:#x}) sha256:{digest}", flush=True)
        ranges.append((name, start, end, digest))

    for block in commands:
        if re.search(r"(?m)^\s*cmd\s+LC_CODE_SIGNATURE\s*$", block):
            offset = int(re.search(r"\bdataoff\s+(\d+)", block)[1])
            size = int(re.search(r"\bdatasize\s+(\d+)", block)[1])
            record("linker signature", offset, size)
        if not re.search(r"(?m)^\s*cmd\s+LC_SEGMENT_64\s*$", block):
            continue
        header, *sections = re.split(r"(?m)^\s*Section\s*$", block)
        segment = re.search(r"\bsegname\s+(\S+)", header)[1]
        size = int(re.search(r"\bfilesize\s+(\d+)", header)[1])
        if size:
            offset = int(re.search(r"\bfileoff\s+(\d+)", header)[1])
            record(segment, offset, size)
        for section in sections:
            name = re.search(r"\bsectname\s+(\S+)", section)[1]
            offset = int(re.search(r"\boffset\s+(\d+)", section)[1])
            size = int(re.search(r"\bsize\s+(\S+)", section)[1], 0)
            # A zero-fill section has no bytes in the file.
            if offset and size:
                record(f"{segment},{name}", offset, size)
    require(any(name == "__TEXT,__text" for name, *_ in ranges), "no code range")
    require(any(name == "linker signature" for name, *_ in ranges), "no signature range")
    return ranges


def macho(path):
    require(b"/link/libvibra_nexus_bridge.a(" not in path.read_bytes(),
            "Mach-O debug map contains the staged runtime archive path")
    header = report("/usr/bin/otool", "-hv", path)
    print(header, flush=True)
    require(re.search(r"(?m)^\s*MH_MAGIC_64\s+ARM64\b.*\bEXECUTE\b", header),
            "expected a 64-bit ARM executable")
    commands = report("/usr/bin/otool", "-l", path)
    fields = {}
    blocks = re.split(r"(?m)^Load command \d+\n", commands)
    for block in blocks:
        kind = re.search(r"(?m)^\s*cmd\s+(LC_\w+)$", block)
        if kind and kind[1] in {"LC_UUID", "LC_BUILD_VERSION", "LC_RPATH",
                                 "LC_LOAD_DYLIB", "LC_CODE_SIGNATURE"}:
            fields.setdefault(kind[1], []).append(block.strip())
    print(f"Mach-O {fields}", flush=True)
    for key in ("LC_BUILD_VERSION", "LC_CODE_SIGNATURE", "LC_UUID"):
        require(len(fields.get(key, [])) == 1, fields)
    uuid = re.search(r"(?m)^\s*uuid\s+([0-9a-fA-F-]{36})\s*$", fields["LC_UUID"][0])
    require(uuid, "missing Mach-O UUID")
    libraries = [re.search(r"(?m)^\s*name\s+(.+?)\s+\(offset \d+\)", entry)[1]
                 for entry in fields.get("LC_LOAD_DYLIB", [])]
    print(f"Mach-O ordered libraries {libraries}", flush=True)
    require(libraries and all(name.startswith(("/usr/lib/", "/System/Library/"))
                              for name in libraries), "expected system libraries")
    require("LC_RPATH" not in fields, "unexpected embedded runtime search path")
    version = fields["LC_BUILD_VERSION"][0]
    require(re.search(r"(?m)^\s*minos\s+11\.0(?:\.0)?\s*$", version), version)
    require(re.search(r"(?m)^\s*sdk\s+26\.5(?:\.0)?\s*$", version), version)
    # Preserve and verify the linker's own ad hoc signature, even in a
    # mismatch. No edited or re-signed file can supply a passing comparison.
    report("/usr/bin/codesign", "--verify", "--strict", path)
    signature = report("/usr/bin/codesign", "-d", "--verbose=4", path)
    print(signature, flush=True)
    require("adhoc" in signature and "linker-signed" in signature, signature)
    # The display includes the file's absolute location, which varies by
    # construction. Compare the embedded identifier and CodeDirectory hash
    # in addition to hashing every byte of the actual signature below.
    identifier = re.search(r"(?m)^Identifier=(.+)$", signature)
    cdhash = re.search(r"(?m)^CDHash=([a-f0-9]+)$", signature)
    require(identifier and cdhash, "missing codesign identity")
    print(f"Mach-O UUID {uuid[1]} identifier {identifier[1]} CDHash {cdhash[1]}", flush=True)
    return fields, identifier[1], cdhash[1], mach_ranges(path, blocks)
