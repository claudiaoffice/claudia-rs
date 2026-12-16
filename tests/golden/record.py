"""Writes the golden files (D3018) from the Python core at commit 52af93e, checked out in ``source/``.

For every file of the source's test-document library, ``<format>/<feature>/source.<ext>`` is copied as it is, and
``export.<ext>`` is what the Python core writes for it: the file imported, and the model exported fresh, in the same
format, with the writers' defaults. The fixtures of ``tests/fixtures/office/`` and ``tests/fixtures/fonts/made/`` are
made by the source's writers too.

Run it from the repository's root, with the source's environment (``cd source && uv sync --frozen --all-packages``):

    source/.venv/bin/python tests/golden/record.py

The source is read only, so a second run writes the same bytes; a change in the record means a change in this script.
"""

from __future__ import annotations

import os
import shutil
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

from claudia_composes import TextModel
from claudia_composes_io import docx_to_text, odt_to_text, text_to_docx, text_to_odt
from claudia_computes import AddSheet, SetCells, WorkbookModel, parse_input
from claudia_computes_io import ods_to_workbook, workbook_to_ods, workbook_to_xlsx, xlsx_to_workbook
from claudia_core import Document, MemoryStore
from claudia_creates import SlideModel
from claudia_creates_io import odp_to_slides, pptx_to_slides, slides_to_odp, slides_to_pptx
from claudia_fonts.testing import make_font

ROOT = Path(__file__).resolve().parents[2]
LIBRARY = ROOT / "source" / "test-documents"
GOLDEN = ROOT / "tests" / "golden"
OFFICE = ROOT / "tests" / "fixtures" / "office"
FONTS = ROOT / "tests" / "fixtures" / "fonts" / "made"
#: The time of commit 52af93e. fontTools writes the time a font is made into it unless SOURCE_DATE_EPOCH says otherwise.
SOURCE_DATE_EPOCH = "1797018441"

Import = Callable[[bytes], Any]
Export = Callable[[Any], bytes]

#: Per format, the source's importer and its fresh exporter (not ``apply_edits_to_*``, which patches the original).
WRITERS: dict[str, tuple[Import, Export]] = {
    "docx": (docx_to_text, text_to_docx),
    "odt": (odt_to_text, text_to_odt),
    "xlsx": (xlsx_to_workbook, workbook_to_xlsx),
    "ods": (ods_to_workbook, workbook_to_ods),
    "pptx": (pptx_to_slides, slides_to_pptx),
    "odp": (odp_to_slides, slides_to_odp),
}

#: The fonts the conformance suite makes (``tests/conformance/suite/fonts.py``): file name, family, embedding rules.
MADE_FONTS = [
    ("SourceSerif4-0.ttf", "Source Serif 4", 0x0000),
    ("SourceSerif4-2.ttf", "Source Serif 4", 0x0002),
    ("SourceSerif4-4.ttf", "Source Serif 4", 0x0004),
    ("KeptSans-0.ttf", "Kept Sans", 0x0000),
    ("Inter-0.ttf", "Inter", 0x0000),
    *[(f"Big{n}-0.ttf", f"Big {n}", 0x0000) for n in range(1, 5)],
]


def record_corpus() -> int:
    """Copies every source file of the library into the corpus with its export; returns how many."""
    sources = sorted(LIBRARY.rglob("source.*"))
    for source in sources:
        case = GOLDEN / source.parent.relative_to(LIBRARY)
        case.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, case / source.name)
        (case / f"export{source.suffix}").write_bytes(exported(source))
    return len(sources)


def exported(source: Path) -> bytes:
    """What the Python core writes for ``source``: imported, then exported fresh in the same format."""
    read, write = WRITERS[source.suffix.removeprefix(".")]
    return write(read(source.read_bytes()))


def record_office_files() -> None:
    """The small office files the conformance suite uploads (``uploads.office_file``), one per format."""
    OFFICE.mkdir(parents=True, exist_ok=True)
    for fmt in WRITERS:
        (OFFICE / f"small.{fmt}").write_bytes(small_office_file(fmt))


def small_office_file(fmt: str) -> bytes:
    """A workbook of 41 and ``=A1+1`` in its first column, or an empty text or deck, as ``fmt``."""
    if fmt in ("xlsx", "ods"):
        doc = Document(WorkbookModel(), store=MemoryStore())
        doc.execute(AddSheet("s1", "Sheet1"), author="ann")
        doc.execute(SetCells("s1", ((0, 0, parse_input("41")), (1, 0, parse_input("=A1+1")))), author="ann")
        data: bytes = workbook_to_xlsx(doc.model) if fmt == "xlsx" else workbook_to_ods(doc.model)
    elif fmt in ("docx", "odt"):
        text = TextModel.empty()
        data = text_to_docx(text) if fmt == "docx" else text_to_odt(text)
    else:
        deck = SlideModel.empty()
        data = slides_to_pptx(deck) if fmt == "pptx" else slides_to_odp(deck)
    return data


def record_fonts() -> None:
    """The small fonts with one letter that the conformance suite keeps in documents."""
    FONTS.mkdir(parents=True, exist_ok=True)
    os.environ["SOURCE_DATE_EPOCH"] = SOURCE_DATE_EPOCH
    for name, family, fs_type in MADE_FONTS:
        make_font(FONTS / name, family, fs_type=fs_type)


def main() -> int:
    """Writes the whole record; fails when the source is not beside the repository."""
    if not LIBRARY.is_dir():
        print(f"no test-document library at {LIBRARY}: check out the source at 52af93e there", file=sys.stderr)
        return 1
    count = record_corpus()
    record_office_files()
    record_fonts()
    print(f"{count} cases, {len(WRITERS)} office files, {len(MADE_FONTS)} fonts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
