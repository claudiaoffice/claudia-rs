# Ported from packages/claudia-server/tests/test_server_import.py at 52af93e (D3017)
"""Opening a file from the person's computer (D438-D442): upload it, make a document of it, download it again."""

import base64
import io
import struct
import zipfile
from pathlib import Path

import pytest

from listings import listed
from peer import Peer
from people import ANN, ANN_PW
from uploads import imported, importing, office_file, upload, uploaded, used_up, with_part
from windows import made

EXTRA = "customXml/claudia-test.xml"  # a part Claudia does not know: it must survive the round trip
# The source's library of office files, in the source checked out beside the suite (tests/conformance/README.md).
GOLDEN = Path(__file__).resolve().parents[2] / "golden"  # the source's test documents, one case to a folder (D3018)
TOO_LARGE = 64 * 1024 * 1024 + 1  # one byte past what a standard server takes in an upload


def _with_extra_part(data: bytes) -> bytes:
    return with_part(data, EXTRA, "<kept/>")


def _cell(row, col, typed):
    return {"row": row, "col": col, "input": typed}


def _objects(peer):
    return peer.ok("snapshot", None)["state"]["objects"]


def _gif():
    header = b"GIF89a" + struct.pack("<HHBBB", 40, 20, 0, 0, 0)
    frame = b"\x2c" + struct.pack("<HHHH", 0, 0, 40, 20) + b"\x00" + b"\x02\x01\x00\x00"
    return header + frame + b"\x3b"


# ------------------------------------------------------------------------------------------------ the upload
def test_an_upload_says_what_the_file_is_and_changes_nothing(server, doc, http):
    answer = upload(http, office_file("xlsx")).json()
    assert answer["format"] == "xlsx" and answer["app"] == "computes" and answer["hosted"]
    assert answer["suggested_id"] == "Budget-2026" and answer["kind"] == "Excel workbook"
    assert answer["name"] == "Budget 2026.xlsx" and len(answer["upload"]) > 20
    assert not listed(http, answer["suggested_id"])
    used_up(server, doc, answer["upload"])


@pytest.mark.parametrize(("data", "status"), [(b"%PDF-1.7", 415), (b"PK\x03\x04garbage", 415), (b"x" * TOO_LARGE, 413)])
def test_files_that_cannot_be_opened_or_are_too_large_are_refused(http, data, status):
    assert upload(http, data).status_code == status


def test_only_so_many_uploads_wait_from_one_address(server, doc, http):
    answers = [upload(http, office_file("xlsx")) for _ in range(6)]
    statuses = [answer.status_code for answer in answers]
    assert statuses[:4] == [200] * 4 and statuses[4:] == [503, 503]
    for n, answer in enumerate(answers[:4]):
        used_up(server, f"{doc}-{n}", answer.json()["upload"])


# ------------------------------------------------------------------------------------------- import and round trip
def test_an_imported_workbook_keeps_its_file_and_gives_it_back_with_only_the_edits(server, doc, http):
    original = _with_extra_part(office_file("xlsx"))
    token = uploaded(http, original)
    peer = importing(server, doc, token)
    welcome = peer.hello
    assert welcome["ok"], welcome
    told = welcome["result"]["imported"]
    assert told["format"] == "xlsx" and told["kept"] and told["name"] == "Budget 2026.xlsx"
    assert [step["kind"] for step in peer.ok("log", {})] == ["core.Import"]
    peer.ok("set_cells", {"sheet": "s1", "cells": [_cell(0, 0, "99")]})
    answer = peer.ok("export_office", {"format": "xlsx"})
    peer.close()
    assert answer["patched"] is True
    back = base64.b64decode(answer["data"])
    with zipfile.ZipFile(io.BytesIO(back)) as archive:
        assert archive.read(EXTRA) == b"<kept/>", "what Claudia does not know is still there"
    from claudia_computes_io import xlsx_to_workbook

    book = xlsx_to_workbook(back)
    assert book.serialize()["sheets"][0]["cells"][0][2] is not None
    again = upload(http, original)
    assert again.status_code == 200  # the token was used up; a new upload is fine
    used_up(server, f"{doc}-again", again.json()["upload"])


def test_a_patched_download_says_what_the_edits_it_could_not_write_were(server, doc, http):
    token = uploaded(http, office_file("xlsx"))
    peer = imported(server, doc, token)
    peer.ok("set_cells", {"sheet": "s1", "cells": [_cell(0, 0, "7")]})
    assert peer.ok("export_office", {"format": "xlsx"})["losses"] == []
    rate = {"name": "Rate", "range": {"sheet": "s1", "row0": 0, "col0": 0, "row1": 0, "col1": 0}, "purpose": "input"}
    peer.ok("define_name", {"definition": rate})
    answer = peer.ok("export_office", {"format": "xlsx"})
    peer.close()
    assert answer["patched"] is True
    assert answer["losses"] == [{"kind": "name", "detail": "purpose", "count": 1}]


@pytest.mark.parametrize("fmt", ["xlsx", "ods"])
def test_a_resized_column_is_in_the_patched_download_and_no_loss(server, doc, http, fmt):
    token = uploaded(http, office_file(fmt), name=f"Budget 2026.{fmt}")
    peer = imported(server, doc, token)
    peer.ok("resize_lines", {"sheet": "s1", "axis": "col", "sizes": [[0, 120.0]]})
    peer.ok("resize_lines", {"sheet": "s1", "axis": "row", "sizes": [[2, 40.0]]})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and answer["losses"] == []
    from claudia_computes_io import ods_to_workbook, xlsx_to_workbook

    back = (xlsx_to_workbook if fmt == "xlsx" else ods_to_workbook)(base64.b64decode(answer["data"]))
    sheet = back.sheets["s1"]
    assert (sheet.col_widths.get(0), sheet.row_heights.get(2)) == (120, 40)


@pytest.mark.parametrize("fmt", ["xlsx", "ods"])
def test_a_name_defined_in_the_workbook_is_in_the_patched_download_and_no_loss(server, doc, http, fmt):
    sales = {"name": "Sales", "range": {"sheet": "s1", "row0": 0, "col0": 0, "row1": 0, "col1": 1}}
    token = uploaded(http, office_file(fmt), name=f"Budget 2026.{fmt}")
    peer = imported(server, doc, token)
    peer.ok("define_name", {"definition": sales})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and answer["losses"] == []
    from claudia_computes_io import ods_to_workbook, xlsx_to_workbook

    back = (xlsx_to_workbook if fmt == "xlsx" else ods_to_workbook)(base64.b64decode(answer["data"]))
    assert [named.name for named in back.names] == ["Sales"]


def test_the_file_is_not_kept_when_the_person_says_so_and_the_download_is_written_anew(server, doc, http):
    token = uploaded(http, _with_extra_part(office_file("xlsx")))
    peer = imported(server, doc, token, keep_original=False)
    assert peer.hello["result"]["imported"]["kept"] is False
    answer = peer.ok("export_office", {"format": "xlsx"})
    peer.close()
    assert "patched" not in answer
    with zipfile.ZipFile(io.BytesIO(base64.b64decode(answer["data"]))) as archive:
        assert EXTRA not in archive.namelist()


def test_another_format_is_written_anew(server, doc, http):
    token = uploaded(http, office_file("xlsx"))
    peer = imported(server, doc, token)
    answer = peer.ok("export_office", {"format": "ods"})
    peer.close()
    assert "patched" not in answer and answer["format"] == "ods"


@pytest.mark.parametrize(
    ("extra", "words"),
    [
        ({"upload": "no-such-token", "create": True}, "no longer here"),
        ({"upload": "TOKEN"}, "needs create"),
    ],
)
def test_a_wrong_token_or_a_missing_create_is_refused(server, doc, http, extra, words):
    token = uploaded(http, office_file("xlsx"))
    extra = {k: (token if v == "TOKEN" else v) for k, v in extra.items()}
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, app="computes", **extra)
    answer = peer.hello
    peer.close()
    assert not answer["ok"] and words in answer["error"]["message"]
    used_up(server, f"{doc}-used", token)


def test_a_file_cannot_become_a_document_of_another_app_or_replace_one(server, doc, http):
    token = uploaded(http, office_file("xlsx"))
    peer = importing(server, doc, token, app="composes")
    assert "cannot become a document of composes" in peer.hello["error"]["message"]
    peer.close()
    taken = f"{doc}-taken"
    made(server, taken, app="computes").close()
    # The source asked at the socket without an app (/api/docs/taken/ws); the harness's sockets name the app.
    peer = importing(server, taken, token)
    assert "here already" in peer.hello["error"]["message"]
    peer.close()
    used_up(server, doc, token)


@pytest.mark.parametrize("fmt", ["docx", "odt", "ods", "pptx", "odp"])
def test_every_format_becomes_a_document_of_its_app_and_comes_back_patched(server, doc, http, fmt):
    app = {"docx": "composes", "odt": "composes", "ods": "computes", "pptx": "creates", "odp": "creates"}[fmt]
    token = uploaded(http, office_file(fmt), name=f"file.{fmt}")
    peer = imported(server, doc, token, app=app)
    assert peer.hello["result"]["imported"]["format"] == fmt
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer.get("patched") is True, answer.get("losses")


def test_a_docx_comes_back_patched_with_the_paragraphs_split_and_joined_and_its_table_kept(server, doc, http):
    import docx

    document = docx.Document()
    document.add_paragraph("Hello world")
    document.add_paragraph("Second")
    document.add_table(rows=1, cols=1).cell(0, 0).text = "kept cell"
    document.add_paragraph("Third")
    out = io.BytesIO()
    document.save(out)
    token = uploaded(http, out.getvalue(), name="file.docx")
    peer = imported(server, doc, token, app="composes")
    # SplitParagraph("b1", 5) and JoinParagraphs("b3", "b2", 6) of the source, as a window asks for them
    peer.ok("replace_text", {"paragraph": "b1", "start": 5, "end_paragraph": "b1", "end": 5, "text": "\n"})
    peer.ok("replace_text", {"paragraph": "b2", "start": 6, "end_paragraph": "b3", "end": 0, "text": ""})
    answer = peer.ok("export_office", {"format": "docx"})
    peer.close()
    assert answer["patched"] is True and not any(loss["kind"] == "not-patched" for loss in answer["losses"])
    back = docx.Document(io.BytesIO(base64.b64decode(answer["data"])))
    assert [p.text for p in back.paragraphs] == ["Hello", " world", "SecondThird"]
    assert back.tables[0].cell(0, 0).text == "kept cell"


def _made_by_ann(asset):
    from claudia_core import ImageImport

    return ImageImport.from_data(
        {
            "asset": asset.id,
            "alt": "",
            "imported_by": "ann",
            "imported_at": "2026-11-07T10:00:00.000Z",
            "source": "disk",
            "source_name": "pic.gif",
            "source_path": None,
        }
    )


@pytest.mark.parametrize("fmt", ["docx", "odt"])
def test_a_picture_of_a_file_is_an_object_of_the_text_and_its_new_description_is_patched_into_the_file(
    server, doc, http, fmt
):
    from claudia_composes import DEFAULT_STYLE, Paragraph, ParagraphAnchor, TextModel
    from claudia_composes_io import docx_to_text, odt_to_text, text_to_docx, text_to_odt
    from claudia_core import ImageAsset, ObjectBody, VisualObject, decode_image

    asset: ImageAsset = decode_image(_gif())
    start = TextModel([Paragraph("b1", DEFAULT_STYLE, "Hello world")])
    start.images.define(asset)
    start.insert_object(
        VisualObject(
            ObjectBody("o1", "image", 200, 100, "plain-image", ref=asset.id, imported=_made_by_ann(asset)),
            ParagraphAnchor("b1", 5),
        )
    )
    written, read = (text_to_docx, docx_to_text) if fmt == "docx" else (text_to_odt, odt_to_text)
    token = uploaded(http, written(start), name=f"file.{fmt}")
    peer = imported(server, doc, token, app="composes")
    anchor = next(found for found in _objects(peer) if found["id"] == "o1")["anchor"]
    assert (anchor["kind"], anchor["holder"], anchor["offset"]) == ("paragraph", "b1", 5)
    peer.ok("describe_object", {"id": "o1", "description": "a small picture"})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and not any(loss["kind"] == "not-patched" for loss in answer["losses"])
    back = read(base64.b64decode(answer["data"]))
    found = back.get_object("o1")
    assert (found.body.description, found.anchor) == ("a small picture", ParagraphAnchor("b1", 5))
    assert back.images[found.body.image].data == asset.data


@pytest.mark.parametrize("fmt", ["docx", "odt"])
def test_a_text_box_of_a_file_is_an_object_of_the_text_and_its_new_words_are_patched_into_the_file(
    server, doc, http, fmt
):
    from claudia_composes import DEFAULT_STYLE, Paragraph, ParagraphAnchor, TextModel
    from claudia_composes_io import docx_to_text, odt_to_text, text_to_docx, text_to_odt
    from claudia_core import ObjectBody, VisualObject, paragraph_for

    start = TextModel([Paragraph("b1", DEFAULT_STYLE, "Hello world")])
    body = ObjectBody("o1", "text", 300, 100, "plain-box", paragraph_for("o1", "body", "Some words"))
    start.insert_object(VisualObject(body, ParagraphAnchor("b1", 5)))
    written, read = (text_to_docx, docx_to_text) if fmt == "docx" else (text_to_odt, odt_to_text)
    token = uploaded(http, written(start), name=f"file.{fmt}")
    peer = imported(server, doc, token, app="composes")
    (found,) = _objects(peer)
    anchor = found["anchor"]
    assert (found["kind"], anchor["kind"], anchor["holder"], anchor["offset"]) == ("text", "paragraph", "b1", 5)
    peer.ok("set_text", {"id": found["id"], "text": "Other words"})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and not any(loss["kind"] == "not-patched" for loss in answer["losses"])
    (back,) = read(base64.b64decode(answer["data"])).objects.values()
    assert (back.body.paragraph.text, back.anchor) == ("Other words", ParagraphAnchor("b1", 5))


@pytest.mark.parametrize("fmt", ["pptx", "odp"])
def test_a_deck_with_a_picture_comes_back_patched_with_the_picture_turned_and_described_and_no_loss(
    server, doc, http, fmt
):
    from claudia_core import ImageImport, ObjectBody, VisualObject, decode_image
    from claudia_creates import SlideAnchor, SlideModel
    from claudia_creates_io import odp_to_slides, pptx_to_slides, slides_to_odp, slides_to_pptx

    asset = decode_image(_gif())
    deck = SlideModel.empty()
    deck.images.define(asset)
    record = ImageImport.from_data(
        {
            "asset": asset.id,
            "alt": "a picture",
            "imported_by": "ana",
            "imported_at": "2026-11-07T10:00:00.000Z",
            "source": "disk",
            "source_name": "pic.gif",
            "source_path": None,
        }
    )
    body = ObjectBody("o1", "image", 400, 200, "plain-image", ref=asset.id, imported=record, description="before")
    deck.insert_object(VisualObject(body, SlideAnchor("s1", 100, 150)))
    data = slides_to_pptx(deck) if fmt == "pptx" else slides_to_odp(deck)
    token = uploaded(http, data, name=f"deck.{fmt}")
    peer = imported(server, doc, token, app="creates")
    # turned by 15 degrees the picture's outline still lies on the slide here (D1022)
    peer.ok("move_object", {"id": "o1", "x": 60, "y": 80})
    peer.ok("rotate_object", {"id": "o1", "rotation": 15})
    peer.ok("describe_object", {"id": "o1", "description": "after"})
    if fmt == "odp":
        peer.ok("set_language", {"language": "de"})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and answer["losses"] == []
    back = (pptx_to_slides if fmt == "pptx" else odp_to_slides)(base64.b64decode(answer["data"]))
    found = next(iter(back.objects.values()))
    assert (found.anchor.x, found.anchor.y, found.body.rotation, found.body.description) == (60, 80, 15, "after")
    assert back.images[found.body.image].data == asset.data


@pytest.mark.parametrize("fmt", ["ods", "xlsx"])
def test_a_workbook_with_charts_comes_back_patched_with_a_chart_moved_and_described_and_no_loss(server, doc, http, fmt):
    from claudia_computes import CellAnchor
    from claudia_computes_io import ods_to_workbook, xlsx_to_workbook

    original = (GOLDEN / fmt / "charts" / f"source.{fmt}").read_bytes()
    token = uploaded(http, original, name=f"Sales.{fmt}")
    peer = imported(server, doc, token)
    peer.ok("move_object", {"id": "o1", "row": 14, "col": 2})
    peer.ok("describe_object", {"id": "o1", "description": "Sales per region"})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True and answer["losses"] == []
    back = (ods_to_workbook if fmt == "ods" else xlsx_to_workbook)(base64.b64decode(answer["data"]))
    found = back.objects["o1"]
    assert (found.anchor, found.body.description) == (CellAnchor("s1", 14, 2), "Sales per region")
    assert set(back.charts) == {"c1", "c2"}


def test_a_docx_with_descriptions_as_comments_is_written_anew_and_says_the_kept_file_could_not_take_them(
    server, doc, http
):
    import docx

    document = docx.Document()
    document.add_paragraph("Hello world")
    out = io.BytesIO()
    document.save(out)
    token = uploaded(http, out.getvalue(), name="file.docx")
    peer = imported(server, doc, token, app="composes")
    assert peer.request("name_and_describe", {"id": "b1", "name": "Greeting", "description": "Says hello"})["ok"]
    plain = peer.ok("export_office", {"format": "docx"})
    commented = peer.ok("export_office", {"format": "docx", "description_comments": True})
    peer.close()
    assert plain["patched"] is True
    assert "patched" not in commented
    assert [loss["kind"] for loss in commented["losses"]] == ["not-patched"]
    back = docx.Document(io.BytesIO(base64.b64decode(commented["data"])))
    assert [c.text for c in back.comments] == ["Says hello"]


@pytest.mark.parametrize("fmt", ["docx", "odt"])
def test_a_name_a_person_gave_after_the_import_is_a_bookmark_in_the_patched_download(server, doc, http, fmt):
    """E1.13, D1311: the kept file is patched, and the paragraph she named is bookmarked; no generic name is."""
    import re

    from claudia_composes import Paragraph, TextModel
    from claudia_composes_io import docx_to_text, odt_to_text, text_to_docx, text_to_odt

    words = TextModel([Paragraph("b1", "body", "These are the terms."), Paragraph("b2", "body", "After them.")])
    original = (text_to_docx if fmt == "docx" else text_to_odt)(words)
    token = uploaded(http, original, name=f"file.{fmt}")
    peer = imported(server, doc, token, app="composes")
    first = peer.ok("snapshot", None)["state"]["paragraphs"][0]["id"]
    assert peer.ok("name_and_describe", {"id": first, "name": "Terms", "description": ""})
    answer = peer.ok("export_office", {"format": fmt})
    peer.close()
    assert answer["patched"] is True
    data = base64.b64decode(answer["data"])
    back = (docx_to_text if fmt == "docx" else odt_to_text)(data)
    assert back.thing_name(first) == "Terms"
    body = zipfile.ZipFile(io.BytesIO(data)).read("word/document.xml" if fmt == "docx" else "content.xml").decode()
    assert not re.search(r'name="Paragraph[ _]\d', body)
