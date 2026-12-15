# Ported from packages/claudia-server/tests/test_server_export_offload.py at 52af93e (D3017)
"""An export to another office format is made in the worker pool and answered late, while the server answers everybody
else (E3.17, D1822-D1824; PERF-15, PERF-16).

The source's tests of a pool held at a gate stay there; the two budget tests run the real pool of the server under
test. The files they upload are written here, as plain as the formats allow, where the source made them with its own
writers."""

from __future__ import annotations

import json
import threading
import time
from typing import Any

import pytest

from peer import WAIT_SECONDS, Peer
from uploads import imported, uploaded, zipped
from windows import made

BUDGET = 0.050  # seconds: another person's ping is answered within this while a file is made (§14)


def test_the_protocol_says_an_export_answers_late(http):
    methods = http.get("/api/composes/protocol").json()["methods"]
    assert methods["export_office"]["late"] is True and methods["ping"]["late"] is False


def _pings_while_exported(ann: Peer, other: Peer, fmt: str) -> tuple[dict[str, Any], list[float]]:
    """Ann's export to ``fmt``, and how long each of the other window's pings took while it was made."""
    # The request is sent here and its answer awaited in a thread, so that no ping goes out before the export does.
    ann.socket.send(json.dumps({"id": 2000, "method": "export_office", "params": {"format": fmt}}))
    done = threading.Event()
    answer: dict[str, Any] = {}
    failed: list[BaseException] = []

    def wait() -> None:
        try:
            answer.update(ann.wait_for(2000))
        except BaseException as error:  # handed to the main thread, which re-raises it
            failed.append(error)
        finally:
            done.set()

    threading.Thread(target=wait, daemon=True).start()
    times = []
    deadline = time.monotonic() + WAIT_SECONDS
    while not done.is_set():
        assert time.monotonic() < deadline, f"no answer to the export within {WAIT_SECONDS:.0f}s"
        start = time.perf_counter()
        assert other.request("ping")["ok"]
        times.append(time.perf_counter() - start)
        time.sleep(0.01)  # pacing the pings, not synchronising: the loop ends on the answer
    if failed:
        raise failed[0]
    return answer, times


@pytest.mark.must_not_break("E3.17")
def test_another_document_is_answered_within_50_ms_while_a_long_text_is_exported_to_word(server, doc, http):
    original = _docx([f"Paragraph {i} of a long report, with some words in it." for i in range(5000)])
    token = uploaded(http, original, "report.docx")
    with (
        imported(server, f"{doc}-report", token, app="composes", keep_original=False) as ann,
        made(server, f"{doc}-notes", app="composes") as other,
    ):
        assert other.request("ping")["ok"]  # the pool's processes start before the clock does
        answer, times = _pings_while_exported(ann, other, "docx")
    assert answer["ok"], answer
    assert len(times) >= 3, "the file was made before anybody could notice"
    assert max(times) < BUDGET, f"a ping took {max(times) * 1000:.0f} ms while the file was made"


@pytest.mark.parametrize("fmt", ["xlsx", "ods"])
def test_another_document_is_answered_within_50_ms_while_a_kept_workbook_of_10000_formulas_is_exported(
    server, doc, http, fmt
):  # PERF-15
    data = _xlsx(10_000) if fmt == "xlsx" else _ods(10_000)
    token = uploaded(http, data, f"model.{fmt}")
    with (
        imported(server, f"{doc}-model", token, app="computes") as ann,
        made(server, f"{doc}-notes", app="computes") as other,
    ):
        ann.ok("set_cells", {"sheet": "s1", "cells": [{"row": 0, "col": 2, "input": "42"}]})
        answer, times = _pings_while_exported(ann, other, fmt)
    assert answer["ok"] and answer["result"]["patched"] is True, answer
    assert len(times) >= 3, "the file was made before anybody could notice"
    assert max(times) < BUDGET, f"a ping took {max(times) * 1000:.0f} ms while the file was made"


# -- the files ---------------------------------------------------------------------------------------------------------


_RELS = '<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>'
_OFFICE_DOCUMENT = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument"


def _docx(paragraphs: list[str]) -> bytes:
    """A Word document of plain paragraphs."""
    w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
    body = "".join(f"<w:p><w:r><w:t>{text}</w:t></w:r></w:p>" for text in paragraphs)
    main = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"
    return zipped(
        {
            "[Content_Types].xml": '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>'
            f'<Override PartName="/word/document.xml" ContentType="{main}"/></Types>',
            "_rels/.rels": _RELS.format(
                f'<Relationship Id="rId1" Type="{_OFFICE_DOCUMENT}" Target="word/document.xml"/>'
            ),
            "word/document.xml": f'<?xml version="1.0" encoding="UTF-8"?>\n<w:document xmlns:w="{w}"><w:body>{body}'
            "</w:body></w:document>",
        }
    )


def _xlsx(rows: int) -> bytes:
    """An Excel workbook of one sheet: a number in A and a formula that doubles it in B, on every row."""
    main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    r = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    cells = "".join(
        f'<row r="{n}"><c r="A{n}"><v>{n - 1}</v></c><c r="B{n}"><f>A{n}*2</f><v>{(n - 1) * 2}</v></c></row>'
        for n in range(1, rows + 1)
    )
    sheet_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"
    book_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"
    return zipped(
        {
            "[Content_Types].xml": '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>'
            f'<Override PartName="/xl/workbook.xml" ContentType="{book_type}"/>'
            f'<Override PartName="/xl/worksheets/sheet1.xml" ContentType="{sheet_type}"/></Types>',
            "_rels/.rels": _RELS.format(
                f'<Relationship Id="rId1" Type="{_OFFICE_DOCUMENT}" Target="xl/workbook.xml"/>'
            ),
            "xl/_rels/workbook.xml.rels": _RELS.format(
                f'<Relationship Id="rId1" Type="{r}/worksheet" Target="worksheets/sheet1.xml"/>'
            ),
            "xl/workbook.xml": f'<?xml version="1.0" encoding="UTF-8"?>\n<workbook xmlns="{main}" xmlns:r="{r}">'
            '<sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>',
            "xl/worksheets/sheet1.xml": f'<?xml version="1.0" encoding="UTF-8"?>\n<worksheet xmlns="{main}">'
            f"<sheetData>{cells}</sheetData></worksheet>",
        }
    )


def _ods(rows: int) -> bytes:
    """An OpenDocument spreadsheet of one sheet: a number in A and a formula that doubles it in B, on every row."""
    cells = "".join(
        f'<table:table-row><table:table-cell office:value-type="float" office:value="{n}"/>'
        f'<table:table-cell table:formula="of:=[.A{n + 1}]*2" office:value-type="float" office:value="{n * 2}"/>'
        "</table:table-row>"
        for n in range(rows)
    )
    mimetype = "application/vnd.oasis.opendocument.spreadsheet"
    return zipped(
        {
            "mimetype": mimetype,  # first, and stored uncompressed
            "content.xml": '<?xml version="1.0" encoding="UTF-8"?>\n<office:document-content'
            ' xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"'
            ' xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" office:version="1.3">'
            f'<office:body><office:spreadsheet><table:table table:name="Sheet1">{cells}</table:table>'
            "</office:spreadsheet></office:body></office:document-content>",
            "META-INF/manifest.xml": '<?xml version="1.0" encoding="UTF-8"?>\n<manifest:manifest'
            ' xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3">'
            f'<manifest:file-entry manifest:full-path="/" manifest:media-type="{mimetype}"/>'
            '<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>'
            "</manifest:manifest>",
        },
    )
