"""A server whose font sources are a test's, for the end-to-end tests of E3.13 slice d (``fonts-get.feature``): Python
imports this module at the start of every process that has this folder on its ``PYTHONPATH``, and only then, so the
server itself has no switch for it (as ``tests/e2e/disk``).

``$CLAUDIA_E2E_FONT_SOURCES`` names a folder made with ``claudia_fonts.testing.write_font_sources``: its
``sources.lock.json`` is the server's list of font sources, and the server's downloads are answered from the folder,
never from the internet. The words in the folder's ``orders`` file say what a download does first:

* ``unreachable``: it fails, as when a font source cannot be reached;
* ``slow <seconds>``: it takes that long (so a page can see a Get while it runs);
* anything else, or no file: it is answered at once.
"""

import json
import os
import time
import urllib.error
from pathlib import Path

_FOLDER = os.environ.get("CLAUDIA_E2E_FONT_SOURCES")


def _orders(folder: Path) -> list[str]:
    try:
        return (folder / "orders").read_text(encoding="utf-8").split()
    except OSError:
        return []


def _install(folder: Path) -> None:
    import claudia_file_writer
    from claudia_fonts import FontSources
    from claudia_fonts.testing import served_from

    sources = FontSources.from_data(json.loads((folder / "sources.lock.json").read_text(encoding="utf-8")))
    served = served_from(folder)

    def download(url: str, *, max_bytes: int, timeout: float = 60, hosts=None) -> bytes:  # noqa: ARG001, ANN001
        order = _orders(folder)
        if order[:1] == ["unreachable"]:
            raise urllib.error.URLError("a test's font source cannot be reached")
        if order[:1] == ["slow"]:
            time.sleep(float(order[1]))  # work: a slow font source
        return served(url)

    FontSources.shipped = staticmethod(lambda: sources)  # type: ignore[method-assign]
    claudia_file_writer.download = download  # type: ignore[assignment]


if _FOLDER:
    _install(Path(_FOLDER))
