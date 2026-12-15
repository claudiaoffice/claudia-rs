"""What every object in a composes text must do: the steps of
``claudiaoffice-log/specs/invariants/objects-in-composes.feature`` (PROC-40). The scenarios are written once and run for
each kind of object in their ``Examples``.

The steps every app shares are in ``objects_shared.py``; here are those of a composes text: where the object is
(between two paragraphs), the views, the files, and the end of the text (UX-104). What is particular to a kind (how it
is inserted, how a person works in it, how the history and the printed page show it) is in one class per kind, in
``KINDS``. A pilot kind without a class here skips its scenarios.

Everything is read where a person reads it: the objects and paragraphs on the page, the words in the boxes, where the
caret is, the history panel, the ``#`` list of the chat, the menus, the drawn print preview, the accessibility tree.
"""

from __future__ import annotations

import re
from collections.abc import Callable
from dataclasses import dataclass, field

import pytest
from conftest import Person, _web_server, eventually, steady
from objects_shared import *  # noqa: F403 - the shared steps are fixtures, which pytest finds in this module
from objects_shared import (
    DIALOG,
    MORE_WORDS,
    WORDS,
    Cable,
    Container,
    Floating,
    Picture,
    Scene,
    Shape,
    TextBox,
    assert_visible,
    close_print_preview,
    download_and_open,
    equal,
    hash_list,
    history,
    name_in_dialog,
    print_preview,
    wait_for_entries,
)
from playwright.sync_api import expect
from pytest_bdd import given, parsers, scenarios, then, when
from things import AREA, OBJECTS, insert_picture, insert_text_box, latin_modern

scenarios("../../../claudiaoffice-log/specs/invariants/objects-in-composes.feature")

TEXT = "[data-testid=text]"
PARAGRAPHS = f"{TEXT} [data-paragraph]"
FORMATS = {"OpenDocument": "odt", "Word": "docx"}


# ================================================================================================= reading the page
def text_and_objects(person: Person, selector: str) -> list[str]:
    """The paragraphs and the objects (``selector``) of the text in the order they are on the page: a paragraph is its
    words, without what is drawn into it for others (another person's caret and name), an object is ``OBJECT``."""
    return person.page.evaluate(
        """selector => [...document.querySelectorAll(`[data-testid=text] [data-paragraph], ${selector}`)].map(e => {
              if (e.matches(selector)) return 'OBJECT'
              const words = e.cloneNode(true)
              words.querySelectorAll('[data-skip]').forEach(s => s.remove())
              return words.textContent.trim() })""",
        selector,
    )


def paragraphs(person: Person) -> list[str]:
    return [part for part in text_and_objects(person, ":not(*)") if part != "OBJECT"]


def show_pages(person: Person, on: bool) -> None:
    """View ▸ Page View, a ticked entry: ticks it (``on``) or unticks it (back to the flowing text)."""
    page = person.page
    page.click('.menus .title:text-is("View")')
    entry = page.locator(".menus .drop [role=menuitemcheckbox]", has=page.locator(".label", has_text="Page View"))
    if (entry.get_attribute("aria-checked") == "true") != on:
        entry.click()
    else:
        page.keyboard.press("Escape")
    page.wait_for_selector(".scroller.page", state="attached" if on else "detached")


# ================================================================================================= the kinds
class Table:
    """A table of the text (E9.32), made with Insert ▸ Table… as the dialog offers it."""

    SELECTOR = "[data-testid=table]"
    ADDED = "Add table"  # how the history speaks of adding one
    KIND = "Table"  # how the # list says what a thing is
    #: the entries of the menu bar that change a table, by menu, as the menus of composes have them
    #: (claudia-menus.xlsx); the rest are in the table's own menu (D1612)
    CHANGES = {
        "Insert": ("Table…",),
        "Edit": ("Name & Describe…",),
    }

    def locator(self, person: Person):
        return person.page.locator(self.SELECTOR)

    def area(self, person: Person) -> str:
        return AREA[person.app]

    def go_home(self, person: Person) -> None:
        """A text is one place: nothing to go to."""

    def count(self, person: Person) -> int:
        return self.locator(person).count()

    def own_name(self, person: Person) -> str:
        """The name on its tab."""
        return self.tab(person).inner_text().strip()

    def insert(self, person: Person) -> None:
        before = self.count(person)
        person.menu("Insert", "Table…")
        person.page.wait_for_selector("[data-testid=table-dialog]")
        person.page.click("[data-testid=table-insert]")
        eventually(lambda: equal(self.count(person), before + 1))

    def contents(self, person: Person) -> list[str]:
        """The words of every box, row by row."""
        return person.boxes()

    def box(self, person: Person, row: int, col: int):
        return person.page.locator(f'{self.SELECTOR} [data-box="r{row}/c{col}"]')

    def type_into(self, person: Person, words: tuple[str, ...]) -> None:
        """Type ``words`` into the boxes from where the caret is, a Tab after each (which puts the words in)."""
        for word in words:
            person.page.keyboard.type(word)
            person.page.keyboard.press("Tab")

    def work_in(self, person: Person) -> list[str]:
        """Click into the first box, type the words, a Tab after each, and leave the table; what it shows then."""
        self.box(person, 1, 1).click()
        self.type_into(person, WORDS)
        person.page.keyboard.press("Escape")
        wait_for_entries(person, WORDS)
        return steady(person, lambda: self.contents(person))

    def work_with_mouse(self, person: Person) -> tuple[str, ...]:
        """Into the first body box with the mouse and type, into the next one with the mouse and type, and click back
        (a box takes its words when it is left)."""
        for col, word in enumerate(MORE_WORDS, start=1):
            self.box(person, 2, col).click()
            person.page.keyboard.type(word)
        self.box(person, 2, 1).click()
        return MORE_WORDS

    WRITES = True

    def kept(self, person: Person, words: tuple[str, ...]) -> None:
        wait_for_entries(person, words)

    def keyboard_work(self, person: Person) -> tuple[str, ...]:
        self.type_into(person, WORDS)
        return WORDS

    def inside(self, person: Person) -> bool:
        return person.focused_box() is not None

    def enter_with_keyboard(self, person: Person) -> None:
        """To the end of the first paragraph, the one above it, and the down arrow (D1330)."""
        for key in ("Control+Home", "End", "ArrowDown"):
            person.page.keyboard.press(key)
        eventually(lambda: equal(person.focused_box(), "r1/c1"))

    def leave_with_keyboard(self, person: Person) -> None:
        person.page.keyboard.press("Escape")

    def tab(self, person: Person):
        """The tab with its name, above it: what selects it."""
        return person.page.locator(f"{self.SELECTOR} [data-testid=table-tab]")

    def select(self, person: Person) -> None:
        self.tab(person).click()

    def remove(self, person: Person) -> None:
        """Select it and press Delete."""
        self.select(person)
        person.page.keyboard.press("Delete")

    def try_to_change(self, person: Person) -> None:
        """What someone would try: type into a box, add a row with its keys, delete the table."""
        box = self.box(person, 2, 1)
        box.click()
        person.page.keyboard.type("changed")
        person.page.keyboard.press("Tab")
        box.click()
        person.page.keyboard.press("Shift+Alt+ArrowDown")
        self.remove(person)

    def change_target(self, person: Person):
        """A box of its body: where the entries that change a table would work."""
        return self.box(person, 2, 1)

    def accessible(self, person: Person):
        return person.page.locator(self.SELECTOR).get_by_role("table")

    def times_on_paper(self, drawn: list[tuple[float, float, float, float]]) -> int:
        """How many tables the drawing shows: a table is drawn with a heavier line under its header, so the number of
        heights at which the heaviest line is drawn. Nothing drawn: no table."""
        lines = [item for item in drawn if item[2] > item[3]]
        if not lines:
            return 0
        heaviest = max(item[3] for item in lines)
        return len({round(item[1], 1) for item in lines if item[3] == heaviest})


@pytest.fixture(scope="module")
def stack(tmp_path_factory):
    """The server of composes, given Latin Modern when this computer's TeX has it, so that a container can be drawn."""
    yield from _web_server("--model", "claudia_composes:TextModel", *latin_modern(tmp_path_factory.mktemp("lm")))


KINDS = {"table": Table(), "text box": TextBox(), "shape": Shape(), "picture": Picture(), "container": Container()}
#: the kinds of this file only: a composes step with this group does not match another pilot kind, which then skips
KIND = "(?P<kind>" + "|".join(KINDS) + ")"
TOP, BOTTOM = '(?P<top>[^"]+)', '(?P<bottom>[^"]+)'


def kind_of(name: str):
    return KINDS[name]


@pytest.fixture
def kinds() -> dict:
    return KINDS


# ============================================================================================ what a scenario keeps
@dataclass
class ComposesScene(Scene):
    """What a composes scenario remembers besides: what the end of the text was."""

    end: str = ""  # the kind of object that ends the text (UX-104)
    where: dict = field(default_factory=dict)  # where that object was on the page, before the step under test
    entries: int = 0  # how many entries the history had then
    made: int = 0  # how many of them made a paragraph


@pytest.fixture
def scene() -> ComposesScene:
    return ComposesScene()


# ================================================================================================= background
@given('a new composes document "report" in which I am Ann, an owner')
def _new_document(world, scene):
    ann = world.join("Ann")
    scene.cable = Cable(ann)
    ann.create()


@given('the text has the paragraphs "Before" and "After"')
def _paragraphs(world):
    ann = world.ann
    ann.page.click(TEXT)
    ann.page.keyboard.type("Before")
    ann.page.keyboard.press("Enter")
    ann.page.keyboard.type("After")
    eventually(lambda: equal(paragraphs(ann), ["Before", "After"]))
    wait_for_entries(ann, ("Before", "After"))


@given(parsers.parse('my caret is at the end of "{words}"'))
def _caret_at_end(world, words):
    world.ann.page.click(f'{PARAGRAPHS}:has-text("{words}")')
    world.ann.page.keyboard.press("End")
    eventually(lambda: equal(world.ann.caret(), (words, len(words))))


# ================================================================================================= making and working
@then(parsers.re(rf"I can work in the {KIND} with the keyboard alone, and leave it again with the keyboard alone$"))
def _work_with_keyboard(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    made.leave_with_keyboard(ann)
    eventually(lambda: equal((made.inside(ann), ann.caret() is not None), (False, True)))
    made.enter_with_keyboard(ann)
    typed = made.keyboard_work(ann)
    made.leave_with_keyboard(ann)
    eventually(lambda: equal((made.inside(ann), ann.caret() is not None), (False, True)))
    made.kept(ann, typed)
    scene.worked += typed
    for word in typed:
        assert word in made.contents(ann), f"{word!r} is not in it: {made.contents(ann)!r}"


@then(parsers.re(rf"what I did is shown in the {KIND} and nowhere else on the page$"))
def _only_there(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    shown = steady(ann, lambda: made.contents(ann))
    for word in scene.worked:
        assert shown.count(word) == 1, f"{word!r} is in it {shown.count(word)} times: {shown!r}"
    equal(paragraphs(ann), ["Before", "After"])
    if isinstance(made, Floating):  # the one object of the page, in the layer of the objects
        equal(ann.page.locator(f"{OBJECTS['composes']}, {Table.SELECTOR}").count(), 1)
    else:
        equal(ann.page.locator(f"{TEXT} [data-object], {TEXT} {made.SELECTOR}").count(), 1)
    outside = ann.page.inner_text(TEXT)  # the words of the text area; what a box holds is not among them
    for word in scene.worked:
        assert word not in outside, f"{word!r} is shown outside it, in the text: {outside!r}"


@when(parsers.parse('I type "{words}" at the end of "{paragraph}"'))
def _type_at_end(world, words, paragraph):
    page = world.ann.page
    # a click on its last word, not on its middle: an object that hangs from it may lie over the middle of its box
    end = page.locator(f'{PARAGRAPHS}:has-text("{paragraph}")').evaluate(
        """p => { const w = document.createTreeWalker(p, NodeFilter.SHOW_TEXT); let last = null
             for (let n; (n = w.nextNode()); )
               if (n.textContent.trim() && !n.parentElement.closest('[data-skip]')) last = n
             const r = document.createRange(); r.selectNodeContents(last); const b = [...r.getClientRects()].pop()
             return { x: b.right - 2, y: b.top + b.height / 2 } }"""
    )
    page.mouse.click(end["x"], end["y"])
    page.keyboard.press("End")
    page.keyboard.type(words)
    eventually(lambda: equal(paragraph + words in paragraphs(world.ann), True))


@when(parsers.parse('I type "{words}" at the start of "{paragraph}"'))
def _type_at_start(world, words, paragraph):
    page = world.ann.page
    page.click(f'{PARAGRAPHS}:has-text("{paragraph}")')
    page.keyboard.press("Home")
    page.keyboard.type(words)
    eventually(lambda: equal(words + paragraph in paragraphs(world.ann), True))


# ================================================================================================= it is there once
#: The id of the paragraph whose words are the argument, without what is drawn into it for others.
PARAGRAPH_ID = """words => [...document.querySelectorAll('[data-testid=text] [data-paragraph]')].find(e => {
    const own = e.cloneNode(true); own.querySelectorAll('[data-skip]').forEach(s => s.remove())
    return own.textContent.trim() === words })?.getAttribute('data-paragraph')"""


def paragraph_id(person: Person, words: str) -> str:
    return person.page.evaluate(PARAGRAPH_ID, words)


def floats_between(person: Person, made: Floating, top: str, bottom: str) -> None:
    """An object that floats is between ``top`` and ``bottom`` when it hangs from ``top`` (its anchor mark, shown when
    it is selected), it is drawn once, its top is not above the top of ``top``, and the paragraphs read ``top``,
    ``bottom`` (H6 of the review note)."""
    eventually(lambda: equal(paragraphs(person), [top, bottom]))
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    made.select(person)
    mark = person.page.locator("[data-testid=anchor-mark]")
    eventually(lambda: equal(mark.get_attribute("data-paragraph"), paragraph_id(person, top)))
    person.page.keyboard.press("Escape")
    above = person.page.locator(f'[data-paragraph="{paragraph_id(person, top)}"]').bounding_box()
    box = made.locator(person).first.bounding_box()
    assert box["y"] >= above["y"] - 1, f"it is drawn above {top!r}: {box} and {above}"
    assert_visible(person, made.locator(person).first)


def shown_once_between(person: Person, made, top: str, bottom: str) -> None:
    """The text reads ``top``, the object, ``bottom``, and still does once the page has settled."""
    if isinstance(made, Floating):
        floats_between(person, made, top, bottom)
        return
    want = [top, "OBJECT", bottom]
    eventually(lambda: equal(text_and_objects(person, made.SELECTOR), want))
    equal(steady(person, lambda: text_and_objects(person, made.SELECTOR)), want)
    assert_visible(person, made.locator(person))


@then(parsers.re(rf'the {KIND} is shown once, between "{TOP}" and "{BOTTOM}"$'))
def _shown_between(world, kind, top, bottom):
    shown_once_between(world.ann, kind_of(kind), top, bottom)


@then('the paragraphs "Before" and "After" are as they were')
def _paragraphs_as_they_were(world):
    equal(steady(world.ann, lambda: paragraphs(world.ann)), ["Before", "After"])


@then(parsers.re(rf"there is no {KIND} in the text$"))
def _none(world, kind):
    made = kind_of(kind)
    eventually(lambda: equal(made.count(world.ann), 0))
    equal(steady(world.ann, lambda: made.count(world.ann)), 0)


# ================================================================================================= views
@when("I switch to the page view")
def _page_view(world):
    show_pages(world.ann, on=True)


@when("I switch back to the flow view")
def _flow_view(world):
    close_print_preview(world.ann)
    show_pages(world.ann, on=False)


@then(parsers.re(rf"the {KIND} is shown once on the pages$"))
def _once_on_paper(scene, kind):
    printed, made = scene.printed, kind_of(kind)
    equal((len(printed.where("Before")), len(printed.where("After"))), (1, 1))
    if isinstance(made, Floating):
        # It is drawn where it floats (its paragraph's start, D1068), not in the flow: its words once, its lines once.
        assert len(printed.drawn) == len(set(printed.drawn)), "something is drawn twice, in the same place"
        equal({word: len(printed.where(word)) for word in scene.worked}, dict.fromkeys(scene.worked, 1))
        if made.on_paper(printed) is not None:
            equal(made.on_paper(printed), 1)
        return
    between = printed.between("Before", "After")
    equal(made.times_on_paper(between), 1)
    assert len(printed.drawn) == len(set(printed.drawn)), "something is drawn twice, in the same place"
    equal(len(between), len(printed.drawn))  # and nothing of it above "Before" or below "After"


# ================================================================================================= history
@then(parsers.re(rf'there is no {KIND} in the text, in the "#" list, or in the print preview$'))
def _gone_everywhere(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    eventually(lambda: equal(made.count(ann), 0))
    equal(steady(ann, lambda: made.count(ann)), 0)
    equal([thing for thing in hash_list(ann) if thing[0] == made.KIND], [])
    printed = print_preview(ann)
    close_print_preview(ann)
    equal((made.on_paper(printed) if isinstance(made, Floating) else made.times_on_paper(printed.drawn)) or 0, 0)
    equal([word for word in scene.worked if printed.where(word)], [])


# ================================================================================================= other people
@then(parsers.re(rf'Ben sees the {KIND} once, between "{TOP}" and "{BOTTOM}", as I left it$'))
def _ben_sees_as_left(world, scene, kind, top, bottom):
    ben, made = world.people["Ben"], kind_of(kind)
    shown_once_between(ben, made, top, bottom)
    eventually(lambda: equal(made.contents(ben), scene.left))


# ================================================================================================= names
@then("that name is different from the name of every other thing in the document")
def _name_is_its_own(world, scene):
    ann = world.ann
    others = []
    for index in range(ann.page.locator(PARAGRAPHS).count()):
        ann.page.locator(PARAGRAPHS).nth(index).click()
        others.append(name_in_dialog(ann))
    offered = [name for _, name in hash_list(ann)]
    equal(offered.count(scene.name), 1)  # its own entry
    others += [name for name in offered if name != scene.name]
    assert scene.name not in others, f"{scene.name!r} is also the name of another thing: {others!r}"


# ================================================================================================= files
@when(parsers.parse("I download the document as {format} and open that file as a new document"))
def _download_and_open(world, scene, format, tmp_path):  # noqa: A002 - the word of the step
    scene.copy = download_and_open(world, FORMATS[format], tmp_path)


@when(parsers.parse("I export the document as {format}"))
def _export(world, format):  # noqa: A002 - the word of the step
    ann = world.ann
    ann.menu("File", "Manage", "Export…")
    ann.page.select_option("[data-testid=export-format]", FORMATS[format])
    with ann.page.expect_download(timeout=30000):
        ann.page.click(f'{DIALOG} button:text-is("Export")')


@then("the export says a container that is not drawn yet is left out of the file")
def _left_out(world):
    line = world.ann.page.locator("[data-testid=export-losses] [data-loss=rendering-pending]")
    expect(line).to_contain_text("Containers that are not drawn yet")
    expect(line).to_contain_text("They are left out of the file.")


@then(parsers.re(rf'the new document has the {KIND} once, between "{TOP}" and "{BOTTOM}", with what I put in it$'))
def _copy_has_it(scene, kind, top, bottom):
    made = kind_of(kind)
    back = made.from_file() if isinstance(made, Floating) else made
    shown_once_between(scene.copy, back, top, bottom)
    left = made.as_in_file(scene.left) if isinstance(made, Floating) else scene.left
    cut = len(left) if back is not made else None  # another kind shows more than what it kept of this one
    eventually(lambda: equal(back.contents(scene.copy)[:cut], left))


# ================================================================================================= the end of the text
# UX-104 (D1780 to D1785): whatever ends the text, the caret can go past it. These steps have kinds of their own: every
# kind a person can insert in composes, not only the pilot's table above. A kind that floats is drawn by the object
# layer and hangs from a paragraph; a table and a table of contents stand in the flow after theirs.
NEW_PARAGRAPH = "new paragraph"  # how the history speaks of a paragraph that was made


def by_menu(*path: str):
    """Insert the object with the menu entry ``path``."""
    return lambda person: person.menu(*path)


def insert_table(person: Person) -> None:
    """Insert ▸ Table…, as the dialog offers it."""
    person.menu("Insert", "Table…")
    person.page.wait_for_selector("[data-testid=table-dialog]")
    person.page.click("[data-testid=table-insert]")


@dataclass(frozen=True)
class EndKind:
    """A kind of object as the end of the text needs it: how it is inserted, what is drawn for it, and how the text
    names it when it stands in the flow (``None``: it floats)."""

    make: Callable[[Person], None]
    selector: str = "[data-object]"
    in_flow: str | None = None

    def insert(self, person: Person) -> None:
        before = person.page.locator(self.selector).count()
        self.make(person)
        eventually(lambda: equal(person.page.locator(self.selector).count(), before + 1), seconds=20)

    def box(self, person: Person) -> dict:
        return person.page.locator(self.selector).last.bounding_box()


END_KINDS = {
    "text box": EndKind(insert_text_box),
    "rectangle": EndKind(by_menu("Insert", "Shape", "Rectangle")),
    "picture": EndKind(insert_picture),
    "LaTeX container": EndKind(by_menu("Insert", "Container", "LaTeX")),
    "table": EndKind(insert_table, "[data-testid=table]", "the table"),
    "table of contents": EndKind(
        by_menu("Insert", "Table of Contents"), "[data-testid=contents]", "the table of contents"
    ),
}
END = "(?P<kind>" + "|".join(sorted(END_KINDS, key=len, reverse=True)) + ")"
#: The text in the order it is on the page: a paragraph is its words in quotes, a table or a table of contents its name.
READ_TEXT = """() => [...document.querySelectorAll(
    '[data-testid=text] [data-paragraph], [data-testid=table]')].map(e => {
    if (e.matches('[data-testid=table]')) return 'the table'
    if (e.matches('[data-testid=contents]')) return 'the table of contents'
    const words = e.cloneNode(true)
    words.querySelectorAll('[data-skip]').forEach(s => s.remove())
    return '"' + words.textContent.trim() + '"' })"""
#: Where the caret is drawn (its top and bottom on the screen), when it is in the words of the text.
CARET_BOX = """() => { const s = getSelection(), text = document.querySelector('[data-testid=text]')
    if (!s || !s.rangeCount || document.activeElement !== text) return null
    const r = s.getRangeAt(0), rect = [...r.getClientRects()].find(x => x.height > 0)
    if (rect) return { top: rect.top, bottom: rect.bottom }
    const n = s.focusNode, next = n.nodeType === 1 ? n.childNodes[s.focusOffset] || n : n
    const b = (next.nodeType === 1 ? next : next.parentElement).getBoundingClientRect()
    return { top: b.top, bottom: b.bottom } }"""
#: The top of the line ``word`` is drawn on.
WORD_TOP = """word => {
    const walk = document.createTreeWalker(document.querySelector('[data-testid=text]'), NodeFilter.SHOW_TEXT)
    for (let n = walk.nextNode(); n; n = walk.nextNode()) { const at = n.data.indexOf(word)
      if (at < 0) continue
      const r = document.createRange(); r.setStart(n, at); r.setEnd(n, at + word.length)
      return r.getBoundingClientRect().top }
    return null }"""


#: The bottom of the lowest thing of the text on the screen: a paragraph, a table or an object.
LOWEST = """() => Math.max(...[...document.querySelectorAll(
    '[data-testid=text] [data-paragraph], [data-testid=table], [data-object]')]
    .map(e => e.getBoundingClientRect().bottom))"""


def made_paragraphs(person: Person) -> int:
    """How many entries of the history made a paragraph."""
    return sum(NEW_PARAGRAPH in entry.lower() for entry in history(person))


def text_reads(person: Person) -> list[str]:
    return person.page.evaluate(READ_TEXT)


def wanted(parts: str) -> list[str]:
    """``"Before", "After", the table, "Next"`` as ``text_reads`` gives it."""
    return [part.strip() for part in re.findall(r'"[^"]*"|the [a-z ]+', parts)]


def last_is(person: Person, made: EndKind) -> bool:
    """Whether the object is the last thing in the text: the last in the flow, or floating from the last paragraph."""
    read = text_reads(person)
    if made.in_flow:
        return bool(read) and read[-1] == made.in_flow
    return person.page.evaluate(
        "() => { const last = [...document.querySelectorAll('[data-testid=text] [data-paragraph]')].at(-1)\n"
        "  return [...document.querySelectorAll('[data-wrap-float]')]"
        ".some((room) => room.dataset.hangsFrom === last?.dataset.paragraph) }"
    )


def leave_object(person: Person) -> None:
    """Esc: out of the object just inserted, back to the words of the text (a new object has the keyboard)."""
    person.page.keyboard.press("Escape")
    eventually(lambda: equal(person.page.evaluate("document.activeElement?.dataset.testid"), "text"))


def caret_box(person: Person) -> dict | None:
    return person.page.evaluate(CARET_BOX)


def below(person: Person, made: EndKind, top: float | None, what: str) -> None:
    box = made.box(person)
    assert top is not None, f"{what} is not shown"
    assert top >= box["y"] + box["height"] - 1, (
        f"{what} is at {top:.0f}, the object reaches down to {box['y'] + box['height']:.0f}"
    )


def word_below(person: Person, made: EndKind, word: str) -> None:
    eventually(lambda: below(person, made, person.page.evaluate(WORD_TOP, word), f'"{word}"'))


def caret_below(person: Person, made: EndKind) -> None:
    eventually(lambda: below(person, made, (caret_box(person) or {}).get("top"), "the caret"))


def until_still(person: Person, key: str, most: int = 12) -> None:
    """Press ``key`` until the caret goes no further (it is where it was before the press)."""
    where = lambda: (person.caret(), person.focused_box(), caret_box(person))  # noqa: E731 - read twice below
    last = where()
    for _ in range(most):
        person.page.keyboard.press(key)
        now = steady(person, where, tries=8)
        if now == last:
            return
        last = now
    raise AssertionError(f"the caret still moves after {most} presses of {key}")


# ---------------------------------------------------------------------------------------- making the end of the text
@given(parsers.re(rf"I have inserted an? {END} there$"))
@when(parsers.re(rf"I insert an? {END} there$"))
def _end_insert(world, scene, kind):
    scene.end = kind
    made = END_KINDS[kind]
    made.insert(world.ann)
    scene.where = steady(world.ann, lambda: made.box(world.ann))
    scene.entries = len(history(world.ann))


# ------------------------------------------------------------------------------------------------ going to the end
def at_the_end(person: Person) -> None:
    """Until the caret is at the end of the last paragraph: there, as a person sees it, before the next key."""
    eventually(lambda: equal(person.caret(), (paragraphs(person)[-1], len(paragraphs(person)[-1]))))


def end_and_type(person: Person, made: EndKind, keys: tuple[str, ...], words: str) -> None:
    """Esc, Ctrl+End and then ``keys``, and type ``words``. After an object that floats, the next key comes at once, as
    a fast typist's does; a paragraph after a table or a table of contents is made by the server first."""
    leave_object(person)
    person.page.keyboard.press("Control+End")
    if made.in_flow:
        at_the_end(person)
    for key in keys:
        person.page.keyboard.press(key)
    if words:
        person.page.keyboard.type(words)


@given(parsers.re(r'I have pressed Esc, then Ctrl\+End, and typed "(?P<words>[^"]+)"$'))
@when(parsers.re(r'I press Esc, then Ctrl\+End, and type "(?P<words>[^"]+)"$'))
def _end_type(world, scene, words):
    end_and_type(world.ann, END_KINDS[scene.end], (), words)
    wait_for_entries(world.ann, (words,))
    scene.where = steady(world.ann, lambda: END_KINDS[scene.end].box(world.ann))
    scene.entries = len(history(world.ann))


@given(parsers.re(r'I have pressed Esc, then Ctrl\+End, Enter, and typed "(?P<words>[^"]+)"$'))
@given(parsers.re(r'I have pressed Esc, then Ctrl\+End, then Enter, and typed "(?P<words>[^"]+)"$'))
@when(parsers.re(r'I press Esc, then Ctrl\+End, then Enter, and type "(?P<words>[^"]+)"$'))
def _end_enter_type(world, scene, words):
    scene.made = made_paragraphs(world.ann)
    end_and_type(world.ann, END_KINDS[scene.end], ("Enter",), words)
    wait_for_entries(world.ann, (words,))


@when("I press Esc, then Ctrl+End")
def _end(world, scene):
    end_and_type(world.ann, END_KINDS[scene.end], (), "")


@when(parsers.re(r'I click in the empty space below the (?P<kind>.+) and type "(?P<words>[^"]+)"$'))
def _click_below_end(world, kind, words):
    page = world.ann.page
    leave_object(world.ann)
    left = page.locator(TEXT).bounding_box()["x"]
    lowest = page.evaluate(LOWEST)
    page.mouse.click(left + 40, lowest + 16)  # below the object and below the last line, on the page
    if END_KINDS[kind].in_flow:
        at_the_end(world.ann)  # the paragraph after it is made by the server first (keys before that: UX-109)
    page.keyboard.type(words)


@when(
    parsers.re(
        r'I press Esc, click at the start of "Before", press the down arrow until the caret goes no further,'
        r' and type "(?P<words>[^"]+)"$'
    )
)
def _down_to_end(world, words):
    ann = world.ann
    leave_object(ann)
    ann.page.click(f'{PARAGRAPHS}:has-text("Before")')
    ann.page.keyboard.press("Home")
    until_still(ann, "ArrowDown")
    ann.page.keyboard.type(words)


@when(parsers.re(r'I press Esc, click at the end of "Contents", press the right arrow, and type "(?P<words>[^"]+)"$'))
def _right_past(world, words):
    ann = world.ann
    leave_object(ann)
    ann.page.locator(PARAGRAPHS).filter(has_text=re.compile("^Contents$")).click()
    ann.page.keyboard.press("End")
    eventually(lambda: equal(ann.caret(), ("Contents", len("Contents"))))
    ann.page.keyboard.press("ArrowRight")
    eventually(lambda: equal(ann.caret(), ("", 0)))
    ann.page.keyboard.type(words)


@when('I press Esc, then Ctrl+End, click at the start of "Before", and press Ctrl+End again')
def _there_and_back(world, scene):
    ann = world.ann
    end_and_type(ann, END_KINDS[scene.end], (), "")
    ann.page.click(f'{PARAGRAPHS}:has-text("Before")')
    ann.page.keyboard.press("Home")
    ann.page.keyboard.press("Control+End")


#: A request to make a paragraph leaves the page a while after it was made, as over a slow connection.
SLOW = 1500
SLOW_PARAGRAPHS = """ms => { const send = WebSocket.prototype.send
    WebSocket.prototype.send = function (data) {
      if (!String(data).includes('"add_paragraph_after"')) return send.call(this, data)
      setTimeout(() => send.call(this, data), ms) } }"""


@given("the server takes a while to make a paragraph")
def _slow_paragraphs(world):
    world.ann.page.evaluate(SLOW_PARAGRAPHS, SLOW)


def click_at_end_of(person: Person, words: str) -> None:
    person.page.locator(PARAGRAPHS).filter(has_text=re.compile(f"^{words}$")).click()
    person.page.keyboard.press("End")


@when('I press Esc, then Ctrl+End, click at the end of "Before" at once, and the paragraph has been made')
def _click_meanwhile(world, scene):
    made = len(paragraphs(world.ann))
    leave_object(world.ann)
    world.ann.page.keyboard.press("Control+End")
    click_at_end_of(world.ann, "Before")
    eventually(lambda: equal(len(paragraphs(world.ann)), made + 1))
    world.ann.page.wait_for_timeout(300)  # whatever the answer does to the caret, it has done it by now


@when('I press Esc, then Ctrl+End, click at the end of "Before" at once, press Ctrl+End, and type "Next"')
def _end_twice(world):
    leave_object(world.ann)
    world.ann.page.keyboard.press("Control+End")
    click_at_end_of(world.ann, "Before")
    world.ann.page.keyboard.press("Control+End")
    world.ann.page.keyboard.type("Next")
    world.ann.page.wait_for_timeout(2 * SLOW + 500)  # a second paragraph would have come by now


@when('I click in the empty space below it and type "Next" at once')
def _click_below_at_once(world):
    page = world.ann.page
    leave_object(world.ann)
    left = page.locator(TEXT).bounding_box()["x"]
    page.mouse.click(left + 40, page.evaluate(LOWEST) + 16)
    page.keyboard.type("Next")


@when('I press the down arrow in its last box and type "Next" at once')
def _down_out_of_table(world):
    page = world.ann.page
    page.locator("[data-testid=table] [data-box]").last.click()
    page.keyboard.press("ArrowDown")
    page.keyboard.type("Next")


@when("I press the down arrow in its last box and the up arrow at once")
def _down_and_up(world):
    page = world.ann.page
    page.locator("[data-testid=table] [data-box]").last.click()
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowUp")


@then("my caret is in the last row of the table")
def _in_last_row(world):
    last = world.ann.page.locator("[data-testid=table] [data-box]").last.get_attribute("data-box")
    eventually(lambda: equal((world.ann.focused_box() or "").split("/")[0], last.split("/")[0]))


@when('I press Esc, then Ctrl+End and type "Next" at once')
def _end_at_once(world):
    leave_object(world.ann)
    world.ann.page.keyboard.press("Control+End")
    world.ann.page.keyboard.type("Next")


@then(parsers.parse('my caret is at the end of "{words}"'))
def _my_caret_at_end_of(world, words):
    assert world.ann.caret() == (words, len(words))


@then(parsers.re(rf"when I press Ctrl\+End twice more, exactly one empty paragraph comes after the {END}$"))
def _exactly_one(world, kind):
    for _ in range(2):
        world.ann.page.keyboard.press("Control+End")
    world.ann.page.wait_for_timeout(SLOW + 300)
    read = text_reads(world.ann)
    assert read[read.index(END_KINDS[kind].in_flow) + 1 :] == ['""']


@when(parsers.parse('I press Enter and type "{words}"'))
def _enter_type(world, scene, words):
    scene.made = made_paragraphs(world.ann)
    world.ann.page.keyboard.press("Enter")
    world.ann.page.keyboard.type(words)
    wait_for_entries(world.ann, (words,))


@when("I press Home, then Backspace")
def _home_backspace(world):
    world.ann.page.keyboard.press("Home")
    world.ann.page.keyboard.press("Backspace")


@when(parsers.parse("I undo {times:d} times"))
def _undo_times(world, times):
    for _ in range(times):
        world.ann.menu("Edit", "Undo")


@then(parsers.parse('the caret is at the end of "{words}"'))
def _caret_at_end_of(world, words):
    eventually(lambda: equal(world.ann.caret(), (words, len(words))))


@when("Cleo presses Ctrl+End")
def _cleo_end(world, scene):
    scene.entries = len(history(world.ann))
    cleo = world.people["Cleo"]
    cleo.page.click(f'{PARAGRAPHS}:has-text("Before")')
    cleo.page.keyboard.press("Control+End")


# ------------------------------------------------------------------------------------------------ what it shows
@then(parsers.re(r"the text reads (?P<parts>.+)$"))
def _text_reads(world, parts):
    want = wanted(parts)
    eventually(lambda: equal(text_reads(world.ann), want))
    equal(steady(world.ann, lambda: text_reads(world.ann)), want)


@then(parsers.re(rf'"(?P<word>[^"]+)" is shown below the {END}$'))
def _word_below(world, word, kind):
    word_below(world.ann, END_KINDS[kind], word)


@then(parsers.re(rf'"(?P<word>[^"]+)" is shown below the {END}, in a paragraph of its own$'))
def _word_below_alone(world, word, kind):
    eventually(lambda: equal(word in paragraphs(world.ann), True))
    word_below(world.ann, END_KINDS[kind], word)


@then(parsers.re(r'"(?P<lower>[^"]+)" is shown below "(?P<upper>[^"]+)"$'))
def _below_word(world, lower, upper):
    page = world.ann.page
    eventually(lambda: equal(page.evaluate(WORD_TOP, lower) > page.evaluate(WORD_TOP, upper), True))


@then(parsers.re(rf'the caret is shown after "(?P<word>[^"]+)", not under the {END}$'))
def _caret_after(world, word, kind):
    ann = world.ann
    at_the_end(ann)
    equal(paragraphs(ann)[-1].endswith(word), True)
    caret_below(ann, END_KINDS[kind])


@then(parsers.re(rf"the caret is shown below the {END}, not under it$"))
def _caret_below(world, kind):
    caret_below(world.ann, END_KINDS[kind])


@then(parsers.re(rf'when I type "(?P<word>[^"]+)", "(?P=word)" is shown below the {END}$'))
def _type_then_below(world, word, kind):
    world.ann.page.keyboard.type(word)
    wait_for_entries(world.ann, (word,))
    word_below(world.ann, END_KINDS[kind], word)


@then(parsers.re(rf"the {END} is where it was on the page$"))
def _where_it_was(world, scene, kind):
    made = END_KINDS[kind]
    now = steady(world.ann, lambda: made.box(world.ann))
    # Firefox shapes the words as one run once they are written, which shifts their ends by a fraction of a pixel.
    moved = max(abs(now[side] - scene.where[side]) for side in ("x", "y"))
    assert moved < 1, f"expected {scene.where}, the page shows {now}"


@then(parsers.re(rf"after undo and redo the {END} is still where it was on the page$"))
def _where_it_was_after_redo(world, scene, kind):
    words = text_reads(world.ann)
    world.ann.menu("Edit", "Undo")
    eventually(lambda: _differs(text_reads(world.ann), words))
    _where_it_was(world, scene, kind)
    world.ann.menu("Edit", "Redo")
    eventually(lambda: equal(text_reads(world.ann), words))
    _where_it_was(world, scene, kind)


def _differs(now, before):
    assert now != before


@given('my caret is in the middle of "Before"')
def _middle_of_before(world):
    world.ann.page.locator(PARAGRAPHS).filter(has_text=re.compile("^Before$")).click()
    world.ann.page.keyboard.press("Home")
    for _ in "Bef":
        world.ann.page.keyboard.press("ArrowRight")
    eventually(lambda: equal(world.ann.caret(), ("Before", 3)))


@when('I press Esc and type "xyz" at its place')
def _type_at_its_place(world):
    leave_object(world.ann)
    eventually(lambda: equal(world.ann.caret(), ("Before", 3)))
    world.ann.page.keyboard.type("xyz")


@then("the history has one entry for the new paragraph")
def _one_new_paragraph(world, scene):
    eventually(lambda: equal(made_paragraphs(world.ann), scene.made + 1))
    equal(steady(world.ann, lambda: made_paragraphs(world.ann)), scene.made + 1)


@then(parsers.re(rf"nothing comes after the {END} in the text$"))
def _nothing_after(world, kind):
    made = END_KINDS[kind]
    eventually(lambda: equal(last_is(world.ann, made), True))
    equal(steady(world.ann, lambda: last_is(world.ann, made)), True)


@then(parsers.re(rf'when I reload the page and open "report" again, still nothing comes after the {END}$'))
def _nothing_after_reload(world, kind):
    world.ann.reopen()
    _nothing_after(world, kind)


@then(parsers.re(rf"at most one empty paragraph comes after the {END}$"))
def _at_most_one(world, kind):
    read = steady(world.ann, lambda: text_reads(world.ann))
    after = read[read.index(END_KINDS[kind].in_flow) + 1 :]
    assert after in ([], ['""']), f"after it: {after!r}"


@then("my caret is in the last paragraph of the text")
def _caret_in_last(world):
    at_the_end(world.ann)


@then(parsers.re(rf"nothing comes after the {END} in the text, for her and for me$"))
def _nothing_after_both(world, kind):
    made = END_KINDS[kind]
    for person in (world.people["Cleo"], world.ann):
        equal(steady(person, lambda p=person: last_is(p, made)), True)


@then("the history is as it was")
def _history_unchanged(world, scene):
    equal(steady(world.ann, lambda: len(history(world.ann))), scene.entries)


@then(parsers.re(rf"nothing comes after the {END} in the text of the new document$"))
def _nothing_after_in_copy(scene, kind):
    made = END_KINDS[kind]
    eventually(lambda: equal(last_is(scene.copy, made), True), seconds=20)
