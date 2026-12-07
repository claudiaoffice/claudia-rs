"""Run a command that ends when the process that started it ends, however that one ends (PROC-93).

``python ends_with_parent.py PID COMMAND...`` asks Linux to send it SIGTERM when its parent dies, checks that its
parent is still ``PID`` (it may have died in between), and becomes ``COMMAND``. The test servers of ``live.py`` start
this way: a pytest that is killed, runs into a time limit, or ends with ``os._exit`` after a stack dump never reaches
the ``finally`` that stops them, and they run on, in a session of their own, for days. Elsewhere it only becomes
``COMMAND``: macOS has no such request, and there the ``finally`` is all there is.

Standard library only, and nothing else imported: it runs before the server, once per server.
"""

from __future__ import annotations

import os
import signal
import sys

PR_SET_PDEATHSIG = 1  # from <linux/prctl.h>


def main(argv: list[str]) -> None:
    parent, command = int(argv[1]), argv[2:]
    if sys.platform == "linux":
        import ctypes

        libc = ctypes.CDLL(None, use_errno=True)
        if libc.prctl(PR_SET_PDEATHSIG, signal.SIGTERM) != 0:
            raise OSError(ctypes.get_errno(), "prctl(PR_SET_PDEATHSIG) failed")
        if os.getppid() != parent:  # the parent died before the request was made: nobody is left to stop this one
            sys.exit(1)
    os.execv(command[0], command)  # the request outlives exec: the server itself is what ends


if __name__ == "__main__":
    main(sys.argv)
