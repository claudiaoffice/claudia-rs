"""Files a person opens from her computer: posting one as an upload, making a document of it, and the zip files and
small office files the tests upload."""

from __future__ import annotations

import io
import zipfile
from typing import Any

import httpx

from peer import Peer, Server
from people import ANN, ANN_PW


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
    """A small file of ``fmt``, written by Claudia's own writers (``made`` of the source's test_server_formats.py)."""
    if fmt in ("xlsx", "ods"):
        from claudia_computes import AddSheet, SetCells, WorkbookModel, parse_input
        from claudia_computes_io import workbook_to_ods, workbook_to_xlsx
        from claudia_core import Document, MemoryStore

        doc = Document(WorkbookModel(), store=MemoryStore())
        doc.execute(AddSheet("s1", "Sheet1"), author="ann")
        doc.execute(SetCells("s1", ((0, 0, parse_input("41")), (1, 0, parse_input("=A1+1")))), author="ann")
        data: bytes = workbook_to_xlsx(doc.model) if fmt == "xlsx" else workbook_to_ods(doc.model)
        return data
    if fmt in ("docx", "odt"):
        from claudia_composes import TextModel
        from claudia_composes_io import text_to_docx, text_to_odt

        model = TextModel.restore({**TextModel.empty().serialize()})
        data = text_to_docx(model) if fmt == "docx" else text_to_odt(model)
        return data
    from claudia_creates import SlideModel
    from claudia_creates_io import slides_to_odp, slides_to_pptx

    data = slides_to_pptx(SlideModel.empty()) if fmt == "pptx" else slides_to_odp(SlideModel.empty())
    return data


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
