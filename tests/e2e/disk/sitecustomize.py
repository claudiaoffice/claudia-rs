"""A server disk that fails or is slow on request, for the end-to-end tests of PERF-02 (D2013): Python imports this
module at the start of every process that has this folder on its ``PYTHONPATH``, and only then, so the server itself
has no switch for it.

``$CLAUDIA_E2E_DISK`` names a file whose words say what the server's ``os.fsync`` does next:

* ``fail journal``: the next sync of a document's journal fails, once (the file is emptied then);
* ``slow <seconds>``: every sync takes that long first;
* anything else, or no file: syncs as usual.

**Linux only:** a journal is told from other files by the name ``/proc/self/fd/<fd>`` links to; elsewhere no sync is
taken for a journal's, so ``fail journal`` never fails (the scenario that uses it then fails, it does not pass wrongly).
"""

import os
import time

_ORDERS = os.environ.get("CLAUDIA_E2E_DISK")


def _order() -> list[str]:
    try:
        with open(_ORDERS, encoding="utf-8") as orders:  # noqa: PTH123 - read on every sync, kept plain
            return orders.read().split()
    except OSError:
        return []


def _is_journal(fd: int) -> bool:
    try:
        return os.readlink(f"/proc/self/fd/{fd}").endswith(".journal")
    except OSError:
        return False


def _fsync(fd: int, _real=os.fsync) -> None:
    order = _order()
    if order == ["fail", "journal"] and _is_journal(fd):
        open(_ORDERS, "w").close()  # noqa: PTH123, SIM115 - once
        raise OSError(28, "No space left on device (a test's disk)")
    if order[:1] == ["slow"]:
        time.sleep(float(order[1]))  # work: a slow disk
    _real(fd)


if _ORDERS:
    os.fsync = _fsync
