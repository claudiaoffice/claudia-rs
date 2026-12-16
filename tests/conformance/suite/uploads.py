"""Files a person opens from her computer: posting one as an upload, making a document of it, and the zip files and
small office files the tests upload."""

from __future__ import annotations

import io
import zipfile
from pathlib import Path
from typing import Any

import httpx

from peer import Peer, Server
from people import ANN, ANN_PW

OFFICE = Path(__file__).resolve().parents[2] / "fixtures" / "office"


def upload(http: httpx.Client, data: bytes, name: str = "Budget 2026.xlsx") -> httpx.Response:
    """The server's answer to ``data`` posted as an upload of the file ``name``."""
    return http.post("/api/uploads", content=data, headers={"x-claudia-name": name})


def uploaded(http: httpx.Client, data: bytes, name: str = "Budget 2026.xlsx") -> str:
    """The token of ``data`` posted as an upload of the file ``name``, which the server must take."""
    answer = upload(http, data, name)
    assert answer.status_code == 200, answer.text
    token: str = answer.json()["upload"]
    return token


def importing(
    server: Server,
    doc: str,
    token: str,
    *,
    app: str = "computes",
    user: str = ANN,
    password: str = ANN_PW,
    **hello: Any,
) -> Peer:
    """A window of ``user`` that says hello to make the new document ``doc`` of the upload ``token``, with ``hello``
    besides; the hello may be refused."""
    return Peer(server, doc=doc, user=user, password=password, app=app, create=True, upload=token, **hello)


def imported(server: Server, doc: str, token: str, **options: Any) -> Peer:
    """A window in the new document ``doc`` made of the upload ``token`` (``importing``): the hello must be welcomed."""
    peer = importing(server, doc, token, **options)
    if not peer.hello["ok"]:
        peer.close()
        raise AssertionError(f"the import was refused: {peer.hello}")
    return peer


def used_up(server: Server, doc: str, token: str, app: str = "computes") -> None:
    """Makes ``doc`` of the upload ``token``, so that it no longer waits: a standard server holds only so many uploads
    at once, for every test of a run together."""
    imported(server, doc, token, app=app).close()


def office_file(fmt: str) -> bytes:
    """A small file of ``fmt`` from the fixtures, which Claudia's own writers made at 52af93e (``made`` of the source's
    test_server_formats.py, written down by ``tests/golden/record.py``)."""
    return (OFFICE / f"small.{fmt}").read_bytes()


def unzipped(data: bytes) -> dict[str, bytes]:
    """The parts of a zip file as a client unzips them: their names and their bytes."""
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def zipped(parts: dict[str, Any]) -> bytes:
    """A zip file of ``parts`` in their order: a ``mimetype`` stored as OpenDocument wants it, the rest compressed."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in parts.items():
            archive.writestr(name, data, zipfile.ZIP_STORED if name == "mimetype" else zipfile.ZIP_DEFLATED)
    return buffer.getvalue()


def with_part(data: bytes, name: str, text: str) -> bytes:
    """The zip file ``data`` with the part ``name`` replaced (or added) by ``text``."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(data)) as source, zipfile.ZipFile(buffer, "w") as target:
        for info in source.infolist():
            if info.filename != name:
                target.writestr(info, source.read(info))
        target.writestr(name, text)
    return buffer.getvalue()
