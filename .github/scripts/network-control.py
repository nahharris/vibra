"""Check the isolation inherited by subprocesses before either build."""

import os
import socket
import sys


if sys.platform == "linux":
    # A fresh unshare --net namespace contains only an unconfigured lo.
    interfaces = [name for _, name in socket.if_nameindex()]
    if os.geteuid() == 0 or interfaces != ["lo"]:
        raise RuntimeError(f"expected unprivileged network namespace, got {interfaces}")
    print(f"offline control: uid={os.geteuid()} {os.readlink('/proc/self/ns/net')} {interfaces}")
else:
    raise RuntimeError(f"no Unix offline control for {sys.platform}")
