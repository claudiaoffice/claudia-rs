"""The print preview narrows the menus and keeps its pages: the steps of
``claudiaoffice-log/specs/menus/print-preview.feature`` (UX-103, D1760–D1762).

Steps work on what a person sees and does: the menu bar, a key, a paste, the preview's pages, its note and the PDF it
writes. Ben's changes are made in his own window, through the real server. The PDF is read with ``pdftotext``
(poppler, which CI installs for the LaTeX containers). Nothing here calls the server or reads the app's state, except
that a print is checked by the request the page sends to record it (D1271): no browser test can answer a print dialog.
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import type_cells
from test_names import type_paragraphs

scenarios("../../../claudiaoffice-log/specs/menus/print-preview.feature")

WHAT = {"a text": "composes", "a sheet": "computes", "a presentation": "creates"}
PREVIEW = "[data-testid=print-preview]"
PAGE_WORDS = "[data-testid=print-pages] .page svg text"
PAGE_MARKS = "[data-testid=print-pages] .page svg *"
WHY = "Not while the print preview is open."
CONTEXT_MENU = "[role=menu]:not(.menus [role=menu])"
TEXT_BOXES = "[data-testid=slide] .obj.text"


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


def owner_of(world: World, what: str) -> Person:
    ann = world.join("Ann", WHAT[what])
    ann.create()
    return ann


def with_ben(world: World, ann: Person) -> Person:
    """Ben, an editor of Ann's document, with it open in his own window."""
    ben = world.join("Ben")
    ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    return ben


# ------------------------------------------------------------------------------------------------ the preview
def open_preview(person: Person) -> None:
    """File ▸ Print…, until its pages are laid out."""
    person.menu("File", "Print…")
    person.page.wait_for_selector(PREVIEW)
    person.page.wait_for_selector("[data-testid=print-print]:not([disabled])", timeout=30000)


def close_preview(person: Person) -> None:
    person.page.click("[data-testid=print-close]")
    person.page.wait_for_selector(PREVIEW, state="detached")


def words(person: Person) -> list[str]:
    """The paragraphs of the text as they read, without the name another person's caret carries (``data-skip``)."""
    return person.page.eval_on_selector_all(
        "[data-testid=text] [data-paragraph]",
        """els => els.map(e => { const c = e.cloneNode(true); c.querySelectorAll('[data-skip]').forEach(s => s.remove())
                                return c.textContent.trim() })""",
    )


def page_words(person: Person) -> list[str]:
    """The words on the preview's pages, in order: one word per drawn text (a text's line may be drawn in parts)."""
    drawn = person.page.eval_on_selector_all(PAGE_WORDS, "els => els.map(e => e.textContent)")
    return " ".join(drawn).split()


def page_signature(person: Person) -> str:
    """What the preview draws, in short (each mark's tag and size): it changes when something is added to a page."""
    return "".join(person.page.eval_on_selector_all(PAGE_MARKS, "els => els.map(e => e.outerHTML.length + e.tagName)"))


# ------------------------------------------------------------------------------------------------ the menu bar
# A menu's lines: `(off)` after a greyed entry (aria-disabled, so that a click on it still says why, UX-69); separators
# are left out. A menu is closed by its title again.
LINES = """els => els.filter(li => !li.classList.contains('sep'))
  .map(li => li.querySelector('.label').textContent.trim()
    + (li.querySelector('button').getAttribute('aria-disabled') === 'true' ? ' (off)' : ''))"""


def lines(person: Person, title: str) -> list[str]:
    title_button = person.page.locator(f'.menus .title:text-is("{title}")')
    title_button.click()
    person.page.wait_for_selector(".menus .drop")
    try:
        return person.page.eval_on_selector_all(".menus .drop:not(.sub) > li", LINES)
    finally:
        title_button.click()


@given(parsers.re(r"I am the owner of (?P<what>a text|a sheet|a presentation)$"))
def _owner(world, what):
    owner_of(world, what)


@given("I have opened the print preview")
@when("I open the print preview")
@when("I open the print preview again")
def _open(world):
    open_preview(world.ann)


@when("I close the print preview")
def _close(world):
    close_preview(world.ann)


@when("I close the print preview and open it again")
def _close_and_open(world):
    close_preview(world.ann)
    open_preview(world.ann)


@then("the File menu shows only Print…, Close and Quit where the client has it")
def _file_only(world):
    assert lines(world.ann, "File") == ["Print…", "Close"]  # a browser tab has no Quit


@then("the View menu shows only Dark mode")
def _view_only(world):
    assert lines(world.ann, "View") == ["Dark Mode"]


@then("the Preferences menu and the Help menu show all their entries")
def _preferences_and_help(world):
    assert lines(world.ann, "Preferences") == ["Shortcuts", "AI…", "Signing…", "App Language"]
    # Ask ai… is not there on the servers of the tests: they answer with the stand-in (D1615), in the preview or not
    assert lines(world.ann, "Help") == ["How Do I…?", "Documentation", "About"]


@then(parsers.parse('the Edit, Insert, Format and Tools menus each hold only the greyed line "{why}"'))
def _empty_menus(world, why):
    for title in ("Edit", "Insert", "Format", "Tools"):
        (line,) = lines(world.ann, title)
        assert line.endswith(" (off)"), line
        # D1603: "Nothing to insert: not while …" — the menu's own words before the colon
        assert line.removesuffix(" (off)").lower().endswith(why.lower()), line


@then("the Insert menu shows Text Box again")
def _text_box_again(world):
    assert "Text Box" in lines(world.ann, "Insert")


@then("the Edit, Format and Tools menus have entries again")
def _entries_again(world):
    for title in ("Edit", "Format", "Tools"):
        assert any(not line.endswith(" (off)") for line in lines(world.ann, title)), title


@when("I choose File ▸ Print…")
def _choose_print(world):
    page = world.ann.page
    page.evaluate(
        "() => { window.__printed = []; window.__claudiaPrintDialog = (pdf) => window.__printed.push(pdf.length) }"
    )
    world.ann.menu("File", "Print…")


@then("the pages go to print")
def _printed(world):
    eventually(lambda: _assert(world.ann.page.evaluate("window.__printed.length") == 1, "no PDF went to print"))


@when("I open the Insert menu and press Escape")
def _insert_then_escape(world):
    page = world.ann.page
    page.click('.menus .title:text-is("Insert")')
    page.wait_for_selector(".menus .drop")
    page.keyboard.press("Escape")


@then("no menu is open and the preview is still open")
def _menu_closed_preview_open(world):
    page = world.ann.page
    page.wait_for_selector(".menus .drop", state="detached")
    assert page.locator(PREVIEW).count() == 1, "the preview closed with the menu"


@when("I press Escape again")
def _escape_again(world):
    world.ann.page.keyboard.press("Escape")


@then("the preview is closed")
def _preview_closed(world):
    world.ann.page.wait_for_selector(PREVIEW, state="detached")


# ------------------------------------------------------------------------------------------------ other ways in
@given("I am the owner of a presentation with one slide")
def _owner_of_a_presentation(world):
    owner_of(world, "a presentation")


@when("I press the key of Insert ▸ Text Box")
def _press_text_box_key(world):
    world.ann.page.keyboard.press("Control+Alt+b")


@then("the slide has no new text box")
def _no_new_text_box(world):
    ann = world.ann
    close_preview(ann)
    assert ann.page.locator(TEXT_BOXES).count() == 0


@then(parsers.parse('I am told "{words}"'))
def _told(world, words):
    eventually(lambda: _assert(words in world.ann.notices(), world.ann.notices()))


@given(parsers.parse('I am the owner of a text that says "{words}"'))
def _owner_of_a_text_that_says(world, words):
    ann = owner_of(world, "a text")
    type_paragraphs(ann, [words])


@given(parsers.parse('I have copied the word "{word}"'))
def _copied(world, word):
    """From the chat's field: the steps never read or write the clipboard themselves (Firefox asks the person)."""
    page = world.ann.page
    box = page.get_by_label("chat message")
    box.fill(word)
    box.select_text()
    page.keyboard.press("Control+c")
    box.fill("")


@when("I paste")
def _paste(world):
    world.ann.page.locator(PREVIEW).click(position={"x": 5, "y": 60})
    world.ann.page.keyboard.press("Control+v")


@then(parsers.parse('the text still says "{words}" when I close the preview'))
def _still_says(world, words):
    ann = world.ann
    close_preview(ann)
    eventually(lambda: _assert(ann.paragraphs() == [words], ann.paragraphs()))


@when("I open the context menu on a page")
def _context_on_page(world):
    world.ann.page.locator("[data-testid=print-pages] .page").first.click(button="right")


@then("it offers nothing that changes the sheet")
def _context_offers_nothing(world):
    page = world.ann.page
    if page.locator(CONTEXT_MENU).count():
        enabled = page.eval_on_selector_all(
            f"{CONTEXT_MENU} [role=menuitem]:not([disabled]):not([aria-disabled=true])", "els => els.length"
        )
        assert enabled == 0, f"{enabled} entries offered on a page of the preview"


@when(parsers.parse('I send the chat message "{text}"'))
def _send_chat(world, text):
    page = world.ann.page
    page.get_by_label("chat message").click()
    page.keyboard.type(text)
    page.keyboard.press("Enter")


@then(parsers.parse('the chat shows "{text}"'))
def _chat_shows(world, text):
    eventually(lambda: _assert(text in world.ann.page.locator(".chat").inner_text(), "not in the chat"))


# ------------------------------------------------------------------------------------------------ the frozen pages
@given(parsers.parse('I am the owner of a text that says "{words}", and Ben is an editor of it'))
def _text_with_ben(world, words):
    ann = owner_of(world, "a text")
    type_paragraphs(ann, [words])
    with_ben(world, ann)


@given("I am the owner of a text, and Ben is an editor of it")
def _plain_text_with_ben(world):
    ann = owner_of(world, "a text")
    type_paragraphs(ann, ["Plans"])
    with_ben(world, ann)


@given("I am the owner of a presentation with one slide, and Ben is an editor of it")
def _presentation_with_ben(world):
    with_ben(world, owner_of(world, "a presentation"))


@given(parsers.parse('I am the owner of a sheet with "{value}" in A1, and Ben is an editor of it'))
def _sheet_with_ben(world, value):
    ann = owner_of(world, "a sheet")
    type_cells(ann, {"A1": value})
    with_ben(world, ann)


@given(parsers.parse('Ben has added a paragraph "{words}" in his window'))
@when(parsers.parse('Ben adds a paragraph "{words}" in his window'))
def _ben_adds(world, words):
    ben = world.people["Ben"]
    type_paragraphs(ben, [words])
    world.ann.page.wait_for_selector("[data-testid=print-moved]")


@when("Ben changes the text in his window")
def _ben_changes(world):
    _ben_adds(world, "More plans")


@when("Ben inserts a text box on the slide in his window")
def _ben_inserts_text_box(world):
    world.scene_signature = page_signature(world.ann)
    ben = world.people["Ben"]
    ben.menu("Insert", "Text Box")
    ben.page.wait_for_selector(TEXT_BOXES)
    world.ann.page.wait_for_selector("[data-testid=print-moved]")


@given(parsers.parse('Ben has typed "{value}" in A1 in his window'))
def _ben_types_cell(world, value):
    ben = world.people["Ben"]
    type_cells(ben, {"A1": value})
    world.ann.page.wait_for_selector("[data-testid=print-moved]")


@then(parsers.parse('my preview still shows only "{words}"'))
def _still_only(world, words):
    assert page_words(world.ann) == [words]


@then(parsers.parse('my preview says "{note}"'))
def _preview_says(world, note):
    assert world.ann.page.locator("[data-testid=print-moved]").inner_text().strip().endswith(note)


@then(parsers.parse('my text shows "{first}" and "{second}"'))
def _text_shows(world, first, second):
    eventually(lambda: _assert(words(world.ann) == [first, second], words(world.ann)))


@then(parsers.parse('my preview shows "{first}" and "{second}"'))
def _preview_shows(world, first, second):
    eventually(lambda: _assert(page_words(world.ann) == [first, second], page_words(world.ann)))


@then("my preview shows the slide without it")
def _without_it(world):
    assert page_signature(world.ann) == world.scene_signature


@then("my preview shows the slide with the text box")
def _with_it(world):
    assert page_signature(world.ann) != world.scene_signature


@when("I download the PDF from the preview")
def _download_pdf(world, tmp_path):
    page = world.ann.page
    with page.expect_download(timeout=30000) as taken:
        page.click("[data-testid=print-download]")
    target = tmp_path / "preview.pdf"
    target.write_bytes(Path(taken.value.path()).read_bytes())
    world.pdf_text = subprocess.run(["pdftotext", str(target), "-"], capture_output=True, text=True, check=True).stdout


@then(parsers.parse('the PDF holds "{kept}" and not "{left}"'))
def _pdf_holds(world, kept, left):
    assert kept in world.pdf_text and left not in world.pdf_text, world.pdf_text


@when(parsers.parse("I choose the paper {paper} in the preview"))
def _choose_paper(world, paper):
    choice = world.ann.page.locator("[data-testid=print-paper] option", has_text=re.compile(rf"^{re.escape(paper)}\b"))
    world.ann.page.select_option("[data-testid=print-paper]", value=choice.first.get_attribute("value"))


@then(parsers.parse('my preview shows "{value}" in A1 on {paper} pages'))
def _shows_on_paper(world, value, paper):
    status = world.ann.page.locator("[data-testid=print-status]")
    eventually(lambda: _assert(paper in status.inner_text(), status.inner_text()))
    words = page_words(world.ann)
    assert value in words and "2" not in words, words


@then(parsers.parse("the sheet prints on {paper} for everybody"))
def _for_everybody(world, paper):
    ben = world.people["Ben"]
    open_preview(ben)
    status = ben.page.locator("[data-testid=print-status]")
    eventually(lambda: _assert(paper in status.inner_text(), status.inner_text()))


@then("the note that the document has changed is announced to a screen reader")
def _announced(world):
    # a live region announces what is put into it: the note is in the preview's role=status region
    assert world.ann.page.locator("[role=status] [data-testid=print-moved]").count() == 1


def _assert(ok: bool, message: object) -> None:
    assert ok, message
