# Ported from packages/claudia-server/tests/test_server_embedded_fonts.py at 52af93e (D3017)
"""An imported file brings the fonts it carries, and an export gives them back (E3.13 slice j; D1048-D1050;
specs/fonts/fonts-imported-with-the-document.feature and the export scenarios of fonts-kept-in-the-document.feature).

Every file is generated here: a document asking for Arial and Source Serif 4 written by Claudia's own writers, with a
font file put in by hand the way LibreOffice (``Fonts/`` and ``svg:font-face-uri``) and Word (``word/fonts/*.odttf``,
obfuscated with the ``w:fontKey`` GUID, ECMA-376 Part 1 17.8.1) put one in.

The source's server had Inter and Carlito only; a standard server has those too (and more), and not Source Serif 4."""

import base64
import hashlib
import re

import pytest
from claudia_composes import TextModel
from claudia_composes_io import docx_to_text, odt_to_text, text_to_docx, text_to_odt
from claudia_computes import WorkbookModel
from claudia_computes_io import workbook_to_ods
from claudia_core import MAX_KEPT_FONT_BYTES
from claudia_creates import SlideModel
from claudia_creates_io import slides_to_odp
from claudia_odf_io import odf_fonts, problems
from claudia_opc_io import docx_fonts

from fonts import SERIF, font, keep
from peer import Peer
from people import ANN, ANN_PW
from uploads import imported, unzipped, uploaded, zipped

GUID = "{6C9A3F1E-2B4D-4E8A-9F70-1D2C3B4A5968}"


# -- files as other programs write them --------------------------------------------------------------------------------
def _odf_carrying(data, family, files):
    """An OpenDocument file as LibreOffice embeds fonts: a part in ``Fonts/``, listed in the manifest, which a font
    face in ``styles.xml`` refers to."""
    parts = unzipped(data)
    uris = "".join(
        f'<svg:font-face-uri xlink:href="Fonts/{family.replace(" ", "")}-{n}.ttf" xlink:type="simple">'
        '<svg:font-face-format svg:string="truetype"/></svg:font-face-uri>'
        for n in range(len(files))
    )
    face = (
        '<office:font-face-decls xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" '
        'xmlns:xlink="http://www.w3.org/1999/xlink">'
        f'<style:font-face style:name="{family}" svg:font-family="\'{family}\'">'
        f"<svg:font-face-src>{uris}</svg:font-face-src></style:font-face></office:font-face-decls>"
    )
    parts["styles.xml"] = re.sub(
        rb"(<office:document-styles[^>]*>)", lambda m: m.group(1) + face.encode(), parts["styles.xml"], count=1
    )
    listed = "".join(
        f'<manifest:file-entry manifest:full-path="Fonts/{family.replace(" ", "")}-{n}.ttf" '
        'manifest:media-type="application/x-font-ttf"/>'
        for n in range(len(files))
    )
    parts["META-INF/manifest.xml"] = parts["META-INF/manifest.xml"].replace(
        b"</manifest:manifest>", listed.encode() + b"</manifest:manifest>"
    )
    for n, data_ in enumerate(files):
        parts[f"Fonts/{family.replace(' ', '')}-{n}.ttf"] = data_
    return zipped(parts)  # ``mimetype`` stays first, as it came


def _obfuscated(data, guid):
    """ECMA-376 Part 1, 17.8.1: the first 32 bytes XORed with the GUID's bytes, read from its last hex digits."""
    digits = guid.strip("{}").replace("-", "")
    key = [int(digits[i : i + 2], 16) for i in range(30, -1, -2)]
    return bytes(b ^ key[i % 16] for i, b in enumerate(data[:32])) + data[32:]


def _docx_carrying(data, family, file, guid=GUID, *, subsetted=False):
    """A Word file as Word embeds a font: an obfuscated part related from the font table, with its key; with
    ``subsetted``, as Word marks a font it embedded only the letters of (``w:subsetted``)."""
    parts = unzipped(data)
    parts["word/fonts/font1.odttf"] = _obfuscated(file, guid)
    parts["word/_rels/fontTable.xml.rels"] = (
        b'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        b'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        b'<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/font" '
        b'Target="fonts/font1.odttf"/></Relationships>'
    )
    parts["word/fontTable.xml"] = parts["word/fontTable.xml"].replace(
        b"</w:fonts>",
        f'<w:font w:name="{family}"><w:embedRegular r:id="rId1" w:fontKey="{guid}"'
        f"{' w:subsetted="1"' if subsetted else ''}/></w:font></w:fonts>".encode(),
    )
    parts["[Content_Types].xml"] = parts["[Content_Types].xml"].replace(
        b"<Default ",
        b'<Default Extension="odttf" ContentType="application/vnd.openxmlformats-officedocument.obfuscatedFont"/>'
        b"<Default ",
        1,
    )
    return zipped(parts)  # ``mimetype`` stays first, as it came


def _text(**fonts):
    model = TextModel.empty()
    for style, family in fonts.items():
        model.styles.set_css(style, {"font-family": family})
    return model


def _made(fmt, data_of_font, family=SERIF):
    """A text document asking for Arial and ``family``, as ``fmt``, carrying ``data_of_font`` for ``family``."""
    model = _text(body="Arial", title=family)
    if fmt == "odt":
        return _odf_carrying(text_to_odt(model), family, [data_of_font])
    return _docx_carrying(text_to_docx(model), family, data_of_font)


# -- a client ----------------------------------------------------------------------------------------------------------
def _opened(server, http, data, name, doc, app="composes", **hello):
    """Import ``data`` as a new document ``doc``, in a window that stays in it."""
    return imported(server, doc, uploaded(http, data, name), app=app, **hello)


def _row(ws, family):
    return next(r for r in ws.ok("fonts_in_document")["fonts"] if r["family"] == family)


def _kept(ws, family=SERIF):
    """What the document keeps, as its window sees it: the bytes it keeps in all, and the files of ``family`` it is
    shown with (the source asked the server's hub for the files the document keeps)."""
    return ws.ok("fonts_in_document")["keep_server"]["kept"], {f["sha256"] for f in _row(ws, family)["here"] or []}


# -- import ------------------------------------------------------------------------------------------------------------
@pytest.mark.parametrize("fmt", ["odt", "docx"])
def test_the_fonts_a_file_carries_are_kept_in_the_document(server, doc, http, tmp_path, fmt):
    serif = font(tmp_path)
    ws = _opened(server, http, _made(fmt, serif), f"Letter.{fmt}", doc)
    assert _row(ws, SERIF)["status"] == "kept"
    assert _kept(ws) == (len(serif), {hashlib.sha256(serif).hexdigest()})
    assert [step["kind"] for step in ws.ok("log", {})] == ["core.Import"], "one history line"
    ws.close()


def test_fonts_in_document_names_the_file_it_was_imported_from_and_what_the_document_keeps(server, doc, http, tmp_path):
    """What Fonts… says above and below the list (fonts-3-fonts-in-this-document.svg): "imported from Letter.odt", a
    kept font this server does not have, and the size of what the document keeps."""
    serif = font(tmp_path)
    ws = _opened(server, http, _made("odt", serif), "Letter.odt", doc)
    answer = ws.ok("fonts_in_document")
    ws.close()
    assert answer["imported_from"] == "Letter.odt"
    line = next(r for r in answer["fonts"] if r["family"] == SERIF)
    assert (line["status"], line["on_server"], line["came_with"]) == ("kept", False, "Letter.odt")
    assert answer["keep_server"]["kept"] == len(serif)


@pytest.mark.parametrize(
    ("app", "fmt", "model", "write"),
    [("creates", "odp", SlideModel, slides_to_odp), ("computes", "ods", WorkbookModel, workbook_to_ods)],
)
def test_a_presentation_and_a_workbook_bring_their_fonts_too_and_give_them_back(
    server, doc, http, tmp_path, app, fmt, model, write
):
    deck, serif = model.empty(), font(tmp_path)
    deck.styles.set_css(deck.styles.ids()[0], {"font-family": SERIF})
    data = _odf_carrying(write(deck), SERIF, [serif])
    ws = _opened(server, http, data, f"Talk.{fmt}", doc, app=app, keep_original=False)
    assert _row(ws, SERIF)["status"] == "kept"
    back = _office_export(ws, fmt)
    ws.close()
    assert [(f.family, f.data) for f in odf_fonts(back)] == [(SERIF, serif)] and problems(back) == []


@pytest.mark.parametrize(("fs_type", "problem"), [(0x0004, "preview-and-print"), (0x0002, "forbids-embedding")])
def test_a_font_whose_rules_do_not_let_a_document_people_edit_keep_it_is_missing_with_the_reason(
    server, doc, http, tmp_path, fs_type, problem
):
    ws = _opened(server, http, _made("docx", font(tmp_path, fs_type=fs_type)), "Letter.docx", doc)
    serif = _row(ws, SERIF)
    assert (serif["status"], serif["problem"]) == ("missing", problem)
    assert _kept(ws) == (0, set())
    ws.close()


def test_a_font_word_carried_only_the_used_letters_of_is_not_kept_and_says_why(server, doc, http, tmp_path):
    """The owner's decision of 2026-11-30: a subset has no shapes for letters typed later, so keeping it would show
    the document as written while new words fall back to another font."""
    data = _docx_carrying(text_to_docx(_text(body="Arial", title=SERIF)), SERIF, font(tmp_path), subsetted=True)
    ws = _opened(server, http, data, "Letter.docx", doc)
    serif = _row(ws, SERIF)
    assert (serif["status"], serif["problem"]) == ("missing", "subsetted")
    assert _kept(ws) == (0, set())
    ws.close()


def test_a_font_the_server_already_has_is_not_kept_from_the_file(server, doc, http, tmp_path):
    ws = _opened(server, http, _made("odt", font(tmp_path, "Inter"), family="Inter"), "Letter.odt", doc)
    inter = _row(ws, "Inter")
    assert (inter["status"], inter["problem"]) == ("as-written", None)
    assert ws.ok("fonts_in_document")["keep_server"]["kept"] == 0
    ws.close()


def test_a_file_with_a_damaged_font_still_opens_and_says_the_font_could_not_be_read(server, doc, http):
    ws = _opened(server, http, _made("docx", b"\x00\x01\x00\x00 not really a font" * 4), "Letter.docx", doc)
    serif = _row(ws, SERIF)
    ws.close()
    assert (serif["status"], serif["problem"]) == ("missing", "unreadable")


def test_an_oversized_font_is_kept_out_and_says_why(server, doc, http, tmp_path):
    ws = _opened(server, http, _made("odt", font(tmp_path, padding=10 * 1024 * 1024)), "Letter.odt", doc)
    serif = _row(ws, SERIF)
    ws.close()
    assert (serif["status"], serif["problem"]) == ("missing", "too-large")


def test_fonts_past_what_a_document_keeps_in_all_are_kept_out_and_say_why(server, doc, http, tmp_path):
    """24 MB a document (D1044): three fonts of 7 MB fit, a fourth does not."""
    model = _text(body="Arial", **{f"heading-{n}": f"Big {n}" for n in range(1, 5)})
    data = text_to_odt(model)
    for n in range(1, 5):
        data = _odf_carrying(data, f"Big {n}", [font(tmp_path, f"Big {n}", padding=7 * 1024 * 1024)])
    ws = _opened(server, http, data, "Letter.odt", doc)
    found = {n: _row(ws, f"Big {n}") for n in range(1, 5)}
    ws.close()
    assert sorted(r["status"] for r in found.values()) == ["kept", "kept", "kept", "missing"]
    assert [r["problem"] for r in found.values() if r["status"] == "missing"] == ["document-full"]


def test_a_font_just_under_the_limit_of_a_file_is_kept(server, doc, http, tmp_path):
    serif = font(tmp_path)
    data = _made("odt", serif + b"\0" * (MAX_KEPT_FONT_BYTES - len(serif)))
    ws = _opened(server, http, data, "Letter.odt", doc)
    assert _row(ws, SERIF)["status"] == "kept"
    ws.close()


# -- export ------------------------------------------------------------------------------------------------------------
def _office_export(ws, fmt):
    return base64.b64decode(ws.ok("export_office", {"format": fmt})["data"])


@pytest.mark.parametrize("keep_original", [False, True])
@pytest.mark.parametrize("fmt", ["odt", "docx"])
def test_a_round_trip_keeps_the_fonts_and_the_original_names(server, doc, http, tmp_path, fmt, keep_original):
    serif = font(tmp_path)
    ws = _opened(server, http, _made(fmt, serif), f"Letter.{fmt}", doc, keep_original=keep_original)
    data = _office_export(ws, fmt)
    ws.close()
    asked = {need.family for need in (odt_to_text if fmt == "odt" else docx_to_text)(data).requirements().fonts}
    assert {"Arial", SERIF} <= asked
    carried = (odf_fonts if fmt == "odt" else docx_fonts)(data)
    assert [(f.family, f.data) for f in carried] == [(SERIF, serif)]
    assert fmt == "docx" or problems(data) == [], "a sound OpenDocument package"


@pytest.mark.parametrize("fmt", ["odt", "docx"])
def test_an_export_embeds_a_kept_font_that_was_never_in_a_file_and_never_a_stand_in(server, doc, tmp_path, fmt):
    """A font a person keeps (slice k) goes into the export too: here kept beside a new document by hand. Calibri is
    shown in Carlito on this server: the file names Calibri, and neither carries nor names Carlito."""
    serif = font(tmp_path)
    ws = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert ws.request("change_style", {"style": "title", "set": {"font-family": SERIF}})["ok"]
    # The source put the file beside the document in the server's process; a window keeps it with Add font….
    keep(ws, SERIF, serif, name="SourceSerif4.ttf")
    assert ws.request("change_style", {"style": "body", "set": {"font-family": "Calibri"}})["ok"]
    assert _row(ws, "Calibri")["stand_in"] == "Carlito"
    data = _office_export(ws, fmt)
    ws.close()
    carried = (odf_fonts if fmt == "odt" else docx_fonts)(data)
    assert [(f.family, f.data) for f in carried] == [(SERIF, serif)]
    written = b"".join(unzipped(data).values())
    assert b"Calibri" in written and b"Carlito" not in written


def test_a_font_no_style_asks_for_any_more_is_not_exported(server, doc, http, tmp_path):
    ws = _opened(server, http, _made("odt", font(tmp_path)), "Letter.odt", doc, keep_original=False)
    assert ws.request("change_style", {"style": "title", "set": {"font-family": "Inter"}})["ok"]
    data = _office_export(ws, "odt")
    ws.close()
    assert odf_fonts(data) == ()


# -- the unencrypted Claudia export (D1270) ----------------------------------------------------------------------------
def test_a_claudia_export_carries_the_kept_fonts_and_importing_it_keeps_them_again(server, doc, http, tmp_path):
    serif = font(tmp_path)
    ws = _opened(server, http, _made("odt", serif), "Letter.odt", doc)
    data = base64.b64decode(ws.ok("export_claudia", {})["data"])
    ws.close()
    again = _opened(server, http, data, "Letter.claudia-export.zip", f"{doc}-again")
    assert _row(again, SERIF)["status"] == "kept"
    assert _kept(again) == (len(serif), {hashlib.sha256(serif).hexdigest()})
    again.close()


def test_a_claudia_export_with_history_carries_the_fonts_of_its_checkpoints(server, doc, http, tmp_path):
    serif = font(tmp_path)
    ws = _opened(server, http, _made("odt", serif), "Letter.odt", doc)
    assert ws.request("save_checkpoint", {"label": "Draft 1"})["ok"]
    assert ws.request("change_style", {"style": "title", "set": {"font-family": "Inter"}})["ok"]
    without = ws.ok("export_claudia", {})["data"]
    with_history = ws.ok("export_claudia", {"include_history": True})["data"]
    ws.close()

    def font_parts(data):
        return [n for n in unzipped(base64.b64decode(data)) if n.startswith("fonts/")]

    assert font_parts(without) == []
    assert font_parts(with_history) == [f"fonts/{hashlib.sha256(serif).hexdigest()}"]
