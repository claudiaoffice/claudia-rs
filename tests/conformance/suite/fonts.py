"""Font files of the tests of the fonts a document keeps, and keeping one in a document as Add font… does."""

from __future__ import annotations

import base64
from pathlib import Path

from claudia_fonts.testing import make_font

from peer import Peer

SERIF = "Source Serif 4"
"""A family the standard server does not have."""


def font(tmp_path: Path, family: str = SERIF, *, fs_type: int = 0, padding: int = 0) -> bytes:
    """A font file of ``family`` with the embedding rules ``fs_type``, ``padding`` zero bytes longer."""
    path = make_font(tmp_path / f"{family.replace(' ', '')}-{fs_type}.ttf", family, fs_type=fs_type)
    data: bytes = path.read_bytes()
    return data + b"\0" * padding


def keep(peer: Peer, family: str, data: bytes, name: str = "font.ttf") -> None:
    """Keeps the font file ``data`` in ``peer``'s document for ``family``, as Add font… does: checked, then added."""
    checked = peer.ok("check_font_file", {"family": family, "name": name, "data": base64.b64encode(data).decode()})
    peer.ok("add_font", {"family": family, "files": [checked["sha256"]]})
