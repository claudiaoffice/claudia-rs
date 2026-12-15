"""File ▸ Download: the sealed Claudia file of a document, as a person asks for it and keeps it."""

from __future__ import annotations

import base64
from pathlib import Path
from typing import Any

from peer import Peer


def downloaded(peer: Peer, password: str) -> tuple[dict[str, Any], bytes]:
    """The answer to a download with ``password``, which must be given, and the bytes of the file."""
    result = peer.ok("download_claudia", {"password": password})
    return result, base64.b64decode(result["data"])


def saved(tmp_path: Path, data: bytes, name: str) -> Path:
    """The file ``name`` with ``data`` in it, in a folder of ``tmp_path``: a download as the person keeps it."""
    target = tmp_path / "kept" / name
    target.parent.mkdir(exist_ok=True)
    target.write_bytes(data)
    return target
