"""Check the isolation inherited by subprocesses before either build."""

import errno
import os
import socket
import sys


if sys.platform == "linux":
    # A fresh unshare --net namespace contains only an unconfigured lo.
    interfaces = [name for _, name in socket.if_nameindex()]
    if os.geteuid() == 0 or interfaces != ["lo"]:
        raise RuntimeError(f"expected unprivileged network namespace, got {interfaces}")
    print(f"offline control: uid={os.geteuid()} {os.readlink('/proc/self/ns/net')} {interfaces}")
elif sys.platform == "darwin":
    # No packets leave this host. Require a policy denial, not a timeout,
    # DNS failure, unavailable service or an absent Internet connection.
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
            sock.bind(("127.0.0.1", 0))
            sock.listen(1)
    except OSError as error:
        if error.errno not in (errno.EACCES, errno.EPERM):
            raise
        print(f"offline control: sandbox denied local listener ({error})")
    else:
        raise RuntimeError("sandbox did not deny network access")
else:
    raise RuntimeError(f"no Unix offline control for {sys.platform}")
