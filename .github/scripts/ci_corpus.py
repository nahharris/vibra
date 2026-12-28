"""Qualify the whole corpus once, with its inputs held read-only throughout."""

import hashlib
import os
from pathlib import Path
import stat
import subprocess
import sys


def entries(root):
    # Fail on unreadable paths. Never follow a link or chmod its target.
    if root.is_symlink():
        raise ValueError(f"unexpected link: {root}")
    if root.is_dir():
        for child in root.iterdir():
            yield from entries(child)
    elif not root.is_file():
        raise ValueError(f"not a regular input: {root}")
    yield root


def snapshot(root):
    result = {}
    for path in entries(root):
        if path.is_dir():
            result[path] = None
        else:
            if path.stat().st_mode & 0o222:
                raise ValueError(f"writable corpus file: {path}")
            result[path] = hashlib.sha256(path.read_bytes()).digest()
    return result


def qualify(root, command, *, stdout=None):
    modes = {}
    try:
        for path in entries(root):
            if os.name != "nt" or path.is_file():
                mode = stat.S_IMODE(path.stat().st_mode)
                modes[path] = mode
                path.chmod(mode & ~0o222)
        before = snapshot(root)
        result = subprocess.run(command, check=False, stdout=stdout)
        after = snapshot(root)
        if before != after:
            changed = sorted(set(before.items()) ^ set(after.items()), key=lambda item: item[0])
            raise ValueError(f"corpus changed during qualification: {changed[0][0]}")
        print(f"Verified read-only corpus ({sum(v is not None for v in before.values())} files)")
        return result.returncode
    finally:
        for path, mode in reversed(modes.items()):
            if path.exists() and not path.is_symlink():
                path.chmod(mode)


if __name__ == "__main__":
    sys.exit(qualify(Path("conformance"), sys.argv[1:]))
