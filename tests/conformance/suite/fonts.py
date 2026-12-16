"""Font files of the tests of the fonts a document keeps, and keeping one in a document as Add font… does."""

from __future__ import annotations

import base64
from pathlib import Path

from peer import Peer

MADE = Path(__file__).resolve().parents[2] / "fixtures" / "fonts" / "made"
"""The fonts with one letter that ``claudia_fonts.testing.make_font`` made at 52af93e (``tests/golden/record.py``)."""

SERIF = "Source Serif 4"
"""A family the standard server does not have."""


def font(family: str = SERIF, *, fs_type: int = 0, padding: int = 0) -> bytes:
    """The font file of ``family`` with the embedding rules ``fs_type`` from the fixtures, ``padding`` zero bytes
    longer."""
    return (MADE / f"{family.replace(' ', '')}-{fs_type}.ttf").read_bytes() + b"\0" * padding


def keep(peer: Peer, family: str, data: bytes, name: str = "font.ttf") -> None:
    """Keeps the font file ``data`` in ``peer``'s document for ``family``, as Add font… does: checked, then added."""
    checked = peer.ok("check_font_file", {"family": family, "name": name, "data": base64.b64encode(data).decode()})
    peer.ok("add_font", {"family": family, "files": [checked["sha256"]]})
