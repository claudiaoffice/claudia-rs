"""Files of other programs are made without stopping anybody, and say what they do not hold: steps of
``claudiaoffice-log/specs/document-file/office-files-without-waiting.feature`` (E3.17, D1820-D1824; CODE-107,
CODE-150).

Scenarios tagged ``@unit`` or ``@io`` are run by the tests they name, not here. A long text is brought in as a Word file
given to the Open page, as a person would bring one; the saved file is read back as Word reads it."""

from __future__ import annotations

import io
import itertools
import os
from collections.abc import Iterator
from pathlib import Path

import pytest
from claudia_composes_io import text_to_docx
from claudia_computes_io import workbook_to_xlsx
from conftest import Person, World
from docx import Document as WordDocument
from playwright.sync_api import expect
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import type_cells

from claudia_composes import Paragraph, TextModel
from claudia_computes import Sheet, SheetId, WorkbookModel

scenarios("../../../claudiaoffice-log/specs/document-file/office-files-without-waiting.feature")


@pytest.fixture
def world(suite_world: World) -> Iterator[World]:
    """The server of all three apps: an Excel file is a computes document."""
    return suite_world


DIALOG = ".modal"
_documents = itertools.count(1)


class Saved:
    """The file the browser was given by the last export, once it is there."""

    def __init__(self) -> None:
        self.download = None
        self.data: bytes | None = None


def _saved(world: World) -> Saved:
    if not hasattr(world, "saved"):
        world.saved = Saved()
    return world.saved


def _long_report() -> bytes:
    return text_to_docx(
        TextModel(
            [Paragraph(f"p{i}", "body", f"Paragraph {i} of a long report, with some words in it.") for i in range(5000)]
        )
    )


def _imported(world: World, name: str, app: str, file_name: str, data: bytes, tmp_path: Path) -> Person:
    """``data`` given to the Open page as ``file_name`` and opened as Ann's new document ``name`` (its file kept)."""
    ann = Person(world.browser, world.url, f"{name}-{next(_documents)}-{os.getpid()}", "Ann", app)
    world.people["Ann"] = ann
    world.me = world.actor = ann
    target = tmp_path / file_name
    target.write_bytes(data)
    ann.page.goto(world.url + "/", wait_until="domcontentloaded")
    ann.page.set_input_files("input[type=file]", str(target))
    ann.page.locator("input[name=import-name]").wait_for(timeout=30000)
    ann.finish_import()
    ann.wait_until_open(timeout=60000)
    return ann


# -- the documents -------------------------------------------------------------------------------------------------
@given(parsers.parse('a composes document "{name}" of 5,000 paragraphs in which Ann and Ben are editors'))
def _long_shared(world, name, tmp_path):
    ann = _imported(world, name, "composes", "report.docx", _long_report(), tmp_path)
    ann.share(world.join("Ben"), "editor")


@given(parsers.parse('a composes document "{name}" of 5,000 paragraphs in which I am Ann, an owner'))
def _long_mine(world, name, tmp_path):
    _imported(world, name, "composes", "report.docx", _long_report(), tmp_path)


@given("Ann and Ben both have it open")
def _both_open(world):
    ben = world.people["Ben"]
    ben.open()
    ben.wait_until_open(timeout=60000)


@given(parsers.parse('a new composes document "{name}" in which I am Ann, an owner'))
def _new_document(world, name):
    world.join("Ann").create()


@given(parsers.parse('I opened an Excel file "{file_name}" in computes and kept the file'))
def _workbook(world, file_name, tmp_path):
    book = WorkbookModel()
    sheet = Sheet(SheetId("s1"), "Sheet1")
    sheet.cells[(0, 0)] = {"t": "int", "v": 1}
    book.add_sheet(sheet, None)
    book.calculate_loaded()
    _imported(world, file_name.rsplit(".", 1)[0], "computes", file_name, workbook_to_xlsx(book), tmp_path)


@given("I typed a formula in a cell that Excel has no formula for")
def _random(world):
    type_cells(world.ann, {"B2": '=RANDOM("triangular",1,2,3)'})


# -- exporting -----------------------------------------------------------------------------------------------------
#: Notes every sentence the dialog says while the file is made, however short a while it is there.
_WATCH_MAKING = """() => {
  window.__making = []
  const note = () => document.querySelectorAll('[data-testid=export-making]').forEach((e) => {
    const said = e.textContent.trim()
    if (!window.__making.includes(said)) window.__making.push(said)
  })
  new MutationObserver(note).observe(document.body, { childList: true, subtree: true, characterData: true })
}"""


def _press_export_of(person: Person, world: World) -> None:
    """Press Export; the file is taken when the browser is given it, and what the dialog says meanwhile is noted."""
    saved = _saved(world)
    person.page.on("download", lambda download: setattr(saved, "download", download))
    person.page.evaluate(_WATCH_MAKING)
    person.page.click(f'{DIALOG} button:text-is("Export")')


def _export(person: Person, world: World, label: str) -> None:
    """File ▸ Manage ▸ Export…, the format called ``label``, Export."""
    person.menu("File", "Manage")
    person.page.click('.menus [role=menuitem]:has-text("Export…")')
    person.page.select_option("[data-testid=export-format]", label=label)
    _press_export_of(person, world)


def _file(world: World, tmp_path: Path, timeout: float = 120) -> bytes:
    saved = _saved(world)
    page = world.ann.page
    deadline = timeout * 1000
    waited = 0
    while saved.download is None and waited < deadline:
        page.wait_for_timeout(100)
        waited += 100
    assert saved.download is not None, "no file was saved"
    target = tmp_path / saved.download.suggested_filename
    saved.download.save_as(target)
    saved.data = target.read_bytes()
    return saved.data


@when(parsers.parse('Ann exports it as "{label}"'))
@when(parsers.parse('I export it as "{label}"'))
def _exports(world, label):
    _export(world.ann, world, label)


@when(parsers.parse('Ben types "{words}" while Ann\'s file is being made'))
def _ben_types(world, words):
    ben = world.people["Ben"]
    ben.page.click("[data-testid=text]")
    ben.page.keyboard.press("Control+Home")
    ben.page.keyboard.type(words + " ")


@when(parsers.parse('I type "{words}" and at once choose File ▸ Manage ▸ Export… and the format "{label}"'))
def _type_and_export(world, words, label):
    page = world.ann.page
    page.click("[data-testid=text]")
    page.keyboard.type(words)  # the word has not ended: it is still held back when the export is asked for
    world.export_label = label
    world.ann.menu("File", "Manage")
    page.click('.menus [role=menuitem]:has-text("Export…")')
    page.select_option("[data-testid=export-format]", label=label)


@when("I press Export")
def _press_export(world):
    _press_export_of(world.ann, world)


# -- what is seen and what is saved --------------------------------------------------------------------------------
@then(parsers.parse("Ben's words appear in his text at once"))
def _ben_sees(world):
    expect(world.people["Ben"].page.locator("[data-testid=text]")).to_contain_text("still here", timeout=2000)


@then(parsers.parse("Ann sees Ben's words in her text at once"))
def _ann_sees(world):
    expect(world.ann.page.locator("[data-testid=text]")).to_contain_text("still here", timeout=2000)


@then(parsers.parse('Ann\'s file ending in "{ending}" is saved'))
def _ann_saved(world, ending, tmp_path):
    _file(world, tmp_path)
    assert _saved(world).download.suggested_filename.endswith(ending)


@then(parsers.parse('the saved file ending in "{ending}" holds "{words}"'))
def _holds(world, ending, words, tmp_path):
    data = _file(world, tmp_path)
    assert _saved(world).download.suggested_filename.endswith(ending)
    assert any(words in paragraph.text for paragraph in WordDocument(io.BytesIO(data)).paragraphs)


@then(parsers.parse('the dialog says "{head}" with the line "{line}"'))
def _dialog_line(world, head, line):
    result = world.ann.page.locator("[data-testid=export-result]")
    expect(result).to_contain_text(head, timeout=60000)
    expect(result.locator("[data-testid=export-losses]")).to_contain_text(line)


@then(parsers.parse('under it "{hint}"'))
def _under_it(world, hint):
    expect(world.ann.page.locator("[data-testid=export-losses]")).to_contain_text(hint)


@then(parsers.parse('while the file is being made the dialog says "{words}"'))
def _making(world, words):
    expect(world.ann.page.locator("[data-testid=export-result]")).to_contain_text("Exported", timeout=60000)
    assert world.ann.page.evaluate("window.__making") == [words]
