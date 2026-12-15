"""What every object must do in every app: the steps the three invariants files share
(``claudiaoffice-log/specs/invariants/objects-in-*.feature``; the design is
``claudiaoffice-log/notes/invariants-test-lib-architecture.md``).
Not a test file: ``test_objects_in_composes.py`` and its siblings import everything from here with ``*`` (pytest-bdd
finds steps as fixtures of the test module) and add what is their app's own.

What is particular to a kind of object is a ``Kind``; a test file says which kinds it has with a ``kinds`` fixture, a
mapping from the words of its ``Examples`` to its kinds. The steps here read the page where a person reads it: the
history panel, the ``#`` list of the chat, Name & Describe…, the print preview, the menus, the accessibility tree. All
three apps draw these with the same components, so they are read the same way in each.

The connection is lost by pulling the cable: a person's page talks to the server through a pass-through route of
Playwright (``Cable``), and the step closes both ends of every link it carries. The page sees a connection that went
away, as on a real network, and reconnects by itself. The app's Background puts the cable in, before the document is
made.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Protocol

import pytest
from conftest import Person, World, eventually, steady
from playwright.sync_api import TimeoutError as PlaywrightTimeout
from playwright.sync_api import expect
from pytest_bdd import given, parsers, then, when
from test_names import choose
from things import AREA, OBJECTS, drag_by, insert_container, insert_picture, insert_shape, insert_text_box

HISTORY = "ol.log > li.entry .what"
CHAT = ".write [role=combobox]"
OPTIONS = "#chat-reference-list [role=option]"
DIALOG = ".modal"
PRINT_PAGES = "[data-testid=print-pages] .page svg"
OFF = "e => e.disabled || e.getAttribute('aria-disabled') === 'true'"  # an entry shown as unavailable

WORDS = ("Crop", "Kilos")
MORE_WORDS = ("Kale", "12")

#: Every kind of the pilot, in the words of the ``Examples``; a test file has some of them (its ``kinds`` fixture).
PILOT = ("table", "text box", "shape", "picture", "container")
KIND = "(?P<kind>" + "|".join(PILOT) + ")"
DOCUMENT = "(?:document|workbook|presentation)"


# ================================================================================================= reading the page
def equal(got, want) -> None:
    assert got == want, f"expected {want!r}, the page shows {got!r}"


def disabled(locator) -> bool:
    return locator.evaluate(OFF)


def open_for_writing(target, editor) -> None:
    """Double-click ``target`` until ``editor`` shows: a double click that comes just after the object was made or
    dropped can come before it is ready, and it then opens nothing (CI, 2026-12-06)."""

    def open_it() -> None:
        if not editor.count():
            target.dblclick()
        try:
            editor.first.wait_for(timeout=3000)
        except PlaywrightTimeout as late:
            raise AssertionError("it did not open for writing") from late

    eventually(open_it, seconds=20)


def assert_visible(person: Person, locator, area_of: str | None = None) -> None:
    """It has a size and lies inside the document's area (the "always" check 3 of the specs README): ``area_of``, or
    the area of the app's documents."""
    area = person.page.locator(area_of or AREA[person.app]).bounding_box()
    box = locator.bounding_box()
    assert box and box["width"] > 8 and box["height"] > 8, f"it has no size: {box}"
    assert area and box["x"] >= area["x"] - 1 and box["x"] + box["width"] <= area["x"] + area["width"] + 1, (
        f"it sticks out of the document's area: {box} in {area}"
    )


def history(person: Person) -> list[str]:
    """What each entry of the history panel says was done, in order."""
    return person.page.eval_on_selector_all(HISTORY, "els => els.map(e => e.textContent.replace(/\\s+/g, ' ').trim())")


def wait_for_entries(person: Person, words: tuple[str, ...]) -> None:
    """Until the history has an entry for each of ``words`` being typed: the server has them."""
    eventually(lambda: equal([w for w in words if not any(f"“{w}”" in e for e in history(person))], []))


def hash_list(person: Person) -> list[tuple[str, str]]:
    """What the ``#`` list of the chat offers: (kind, name) of each thing."""
    page = person.page
    page.click(CHAT)
    page.keyboard.press("Control+a")
    page.keyboard.press("Backspace")
    page.keyboard.type("#")
    page.wait_for_selector(OPTIONS)
    offered = steady(
        person,
        lambda: page.eval_on_selector_all(
            OPTIONS,
            "els => els.map(e => ['.kind', '.nm'].map(part => e.querySelector(part)?.textContent.trim() ?? ''))",
        ),
    )
    page.keyboard.press("Escape")
    page.keyboard.press("Control+a")
    page.keyboard.press("Backspace")
    page.locator(CHAT).blur()  # while the caret is in the chat, a click on a thing writes a reference to it (D551)
    return [tuple(thing) for thing in offered]


def name_in_dialog(person: Person) -> str:
    """The name Name & describe… shows for what is selected or has the caret; the dialog is closed again."""
    choose(person, "Name & Describe…")
    field_ = person.page.locator(f"{DIALOG} input[type=text]")
    field_.wait_for()
    name = field_.input_value()
    person.page.keyboard.press("Escape")
    person.page.wait_for_selector(DIALOG, state="detached")
    return name


@dataclass
class Printed:
    """What the print preview draws: each word with its place, each drawn line or area with its box (in points)."""

    words: list[tuple[str, float]]  # the words and the height of their line on the page, page after page
    drawn: list[tuple[float, float, float, float]]  # x, y, width and height of each, page after page
    images: list[tuple[float, float, float, float]] = field(default_factory=list)  # each picture drawn, its box
    drawings: int = 0  # the objects drawn as outlines cut to their frame (a container's drawing), page after page

    def where(self, word: str) -> list[float]:
        return [y for words, y in self.words if words == word]

    def between(self, top: str, bottom: str) -> list[tuple[float, float, float, float]]:
        """What is drawn below the line of ``top`` and above the line of ``bottom`` (on one page, as in these tests)."""
        (upper,), (lower,) = self.where(top), self.where(bottom)
        return [item for item in self.drawn if upper < item[1] < lower]


def printed_pages(person: Person) -> list[Printed]:
    """File ▸ Print…, and what each of its pages shows once they stopped changing, page after page."""
    person.menu("File", "Print…")
    page = person.page
    page.wait_for_selector(PRINT_PAGES, timeout=30000)
    pages = steady(
        person,
        lambda: page.eval_on_selector_all(
            PRINT_PAGES,
            """svgs => svgs.map(svg => ({
                 words: [...svg.querySelectorAll('text')].map(t => [t.textContent, t.getBBox().y + t.getBBox().height]),
                 drawn: [...svg.querySelectorAll('path')].map(p => { const b = p.getBBox()
                          return [b.x, b.y, b.width, b.height] }),
                 images: [...svg.querySelectorAll('image')].map(p => { const b = p.getBBox()
                          return [b.x, b.y, b.width, b.height] }),
                 drawings: [...svg.querySelectorAll('g[clip-path]')]
                          .filter(g => g.querySelector('path') && !g.querySelector('image')
                                       && !g.parentElement.closest('g[clip-path]')).length }))""",
        ),
    )
    return [
        Printed(
            [tuple(w) for w in one["words"]],
            [tuple(d) for d in one["drawn"]],
            [tuple(d) for d in one["images"]],
            one["drawings"],
        )
        for one in pages
    ]


def print_preview(person: Person) -> Printed:
    """File ▸ Print…, and what its pages show once they stopped changing, all pages as one."""
    pages = printed_pages(person)
    return Printed(
        [w for one in pages for w in one.words],
        [d for one in pages for d in one.drawn],
        [d for one in pages for d in one.images],
        sum(one.drawings for one in pages),
    )


def close_print_preview(person: Person) -> None:
    person.page.click("[data-testid=print-close]")
    person.page.wait_for_selector("[data-testid=print-preview]", state="detached")


def share_and_open(world: World, name: str, role: str) -> Person:
    """``name`` is given ``role`` in Ann's document by Ann and opens it."""
    other = world.join(name)
    world.ann.share(other, role)
    other.open()
    other.wait_until_open()
    return other


def download_and_open(world: World, extension: str, tmp_path: Path) -> Person:
    """File ▸ Manage ▸ Export… as ``extension``, and the file given to the front page as a new document of Ann's."""
    ann = world.ann
    ann.menu("File", "Manage", "Export…")
    ann.page.select_option("[data-testid=export-format]", extension)
    with ann.page.expect_download(timeout=30000) as taken:
        ann.page.click(f'{DIALOG} button:text-is("Export")')
    target = tmp_path / taken.value.suggested_filename
    target.write_bytes(Path(taken.value.path()).read_bytes())
    ann.page.keyboard.press("Escape")
    copy = Person(world.browser, world.url, f"{ann.document}-{extension}", "Ann", app=ann.app)
    world.people["Ann-file"] = copy
    copy.page.goto(world.url + "/", wait_until="domcontentloaded")
    copy.page.set_input_files("input[type=file]", str(target))
    copy.finish_import()
    copy.wait_until_open(timeout=30000)
    return copy


class Cable:
    """Every connection of one browser context, routed through Playwright so that a step can pull it out."""

    def __init__(self, person: Person):
        self.links: list = []
        self.made = 0
        person.context.route_web_socket(re.compile(r"^wss?://"), self._connect)

    def _connect(self, route) -> None:
        server = route.connect_to_server()
        self.links.append((route, server))
        self.made += 1

    def pull(self) -> None:
        """Both ends of every link close, as when the network goes away; the page tries again by itself."""
        links, self.links = self.links, []
        for page_end, server_end in links:
            page_end.close(code=1012, reason="the connection was lost")
            server_end.close()


# ================================================================================================= the kinds
class Kind(Protocol):
    """What is particular to one kind of object; the steps around it are the same for every kind."""

    ADDED: str  # how the history speaks of adding one
    KIND: str  # how the # list says what a thing is
    CHANGES: dict[str, tuple[str, ...]]  # the menu bar's entries that change one, by menu

    def locator(self, person: Person):
        """Every object of this kind on the page."""

    def count(self, person: Person) -> int: ...
    def area(self, person: Person) -> str:
        """The part of the page it lies in, as a selector."""

    def go_home(self, person: Person) -> None:
        """Show the part of the document it is on, as someone who opened the document would go there."""

    def own_name(self, person: Person) -> str:
        """The name it shows or is given, as a person finds it out."""

    def insert(self, person: Person) -> None: ...
    def contents(self, person: Person) -> list[str]:
        """What it shows, as a person would compare it before and after."""

    def work_in(self, person: Person) -> list[str]:
        """Work in it (what that is for the kind: review note A4), leave it; what it shows then."""

    def work_with_mouse(self, person: Person) -> tuple[str, ...]: ...
    def select(self, person: Person) -> None: ...
    def remove(self, person: Person) -> None: ...
    def try_to_change(self, person: Person) -> None:
        """What someone who may not change it would try."""

    def change_target(self, person: Person):
        """Where the entries that change it would work: what a reader clicks to look for them."""

    def accessible(self, person: Person):
        """It as a screen reader finds it."""

    WRITES: bool  # whether working in it writes words that are shown

    def times_on_paper(self, drawn: list[tuple[float, float, float, float]]) -> int: ...


#: How an object's kind shows on the page of each app (the model's word for the kind goes into ``{kind}``).
KIND_MARK = {"composes": ".kind-{kind}", "creates": ".{kind}", "computes": ""}


class Floating:
    """A kind of object the object layer draws, the same in every app: it is found with ``OBJECTS`` of the person's
    app. A subclass says how it is made and what working in it is (review note A4)."""

    MODEL = ""  # the model's word for the kind: text, shape, image, container
    ADDED = ""
    KIND = ""
    WRITES = False  # whether working in it writes words that are shown
    SNAPS = False  # whether a drag puts it on a grid (a slide's, E10.15), so that it lands near the point, not on it
    CHANGES: dict[str, tuple[str, ...]] = {"Edit": ("Name & Describe…",)}

    def make(self, person: Person) -> None:
        raise NotImplementedError

    def kept(self, person: Person, words: tuple[str, ...]) -> None:
        raise NotImplementedError

    def locator(self, person: Person):
        return person.page.locator(OBJECTS[person.app] + KIND_MARK[person.app].format(kind=self.MODEL))

    def count(self, person: Person) -> int:
        return self.locator(person).count()

    def from_file(self) -> Floating:
        """The kind it is when a downloaded file is opened again: itself, as a rule."""
        return self

    def as_in_file(self, left: list[str]) -> list[str]:
        """What of it (``contents``, as I left it) a downloaded file opened again shows."""
        return left

    def insert(self, person: Person) -> None:
        before = self.count(person)
        self.make(person)
        eventually(lambda: equal(self.count(person), before + 1), seconds=20)
        person.page.keyboard.press("Escape")  # a new object may be open for writing: leave it as it is

    def select(self, person: Person) -> None:
        self.locator(person).first.click()

    def own_name(self, person: Person) -> str:
        self.select(person)
        name = name_in_dialog(person)
        person.page.keyboard.press("Escape")
        return name

    def remove(self, person: Person) -> None:
        self.select(person)
        person.page.keyboard.press("Delete")

    def accessible(self, person: Person):
        return self.locator(person).first

    def on_paper(self, printed: Printed) -> int | None:
        """How many of it the print preview draws, by its own lines or picture; ``None``: none (only its words)."""
        return None

    def inside(self, person: Person) -> bool:
        """The keyboard is on it or in it."""
        return person.page.evaluate("s => !!document.activeElement?.closest(s)", OBJECTS[person.app])

    def enter_with_keyboard(self, person: Person) -> None:
        """Tab, from the words of the document to the object after them."""
        person.page.keyboard.press("Tab")
        eventually(lambda: equal(self.inside(person), True))

    def leave_with_keyboard(self, person: Person) -> None:
        person.page.keyboard.press("Escape")

    def area(self, person: Person) -> str:
        """The part of the page the object lies in, as a selector: the document's area of its app."""
        return AREA[person.app]

    def go_home(self, person: Person) -> None:
        """Show the part of the document the object is on, as a person who opened it would go there (a workbook opens
        on its first sheet); in a text, nothing to do."""

    def changes(self, person: Person, act, entries: int = 1) -> None:
        """Do ``act`` and wait until the history has ``entries`` more."""
        before = len(history(person))
        act()
        eventually(lambda: equal(len(history(person)) >= before + entries, True))

    def try_to_change(self, person: Person) -> None:
        """What someone would try: move it with the arrow keys, delete it."""
        self.select(person)
        person.page.keyboard.press("ArrowRight")
        person.page.keyboard.press("Delete")

    def change_target(self, person: Person):
        return self.locator(person).first


class Written(Floating):
    """A kind a person writes words in (a text box, a shape): working in it is writing them (A4). A double click or
    Enter opens it for writing, Enter takes the words, Esc lets go of it."""

    WRITES = True

    def words(self, person: Person):
        return self.locator(person).first.locator(".words")

    def contents(self, person: Person) -> list[str]:
        """Its words, one by one: those it shows, or while it is open for writing those in its editor (on a slide the
        editor takes the place of the words; reading none there typed the next words without a space, UX-133)."""
        shown = self.words(person)
        words = shown.inner_text().split() if shown.count() else []
        if words:
            return words
        # open for writing: the words are in the editor that has the keyboard (on a slide it is drawn over the box)
        return person.page.evaluate(
            "() => { const f = document.activeElement; return f && f.isContentEditable ? f.innerText : '' }"
        ).split()

    WRITTEN = "Edit text"  # how the history speaks of words written in it

    def kept(self, person: Person, words: tuple[str, ...]) -> None:
        """``write`` waits for the server itself."""

    def write(self, person: Person, words: tuple[str, ...]) -> None:
        """From where the caret is in its words (at their end), take them, and wait until the history has them."""
        person.page.keyboard.press("End")
        person.page.keyboard.type((" " if self.contents(person) else "") + " ".join(words))
        person.page.keyboard.press("Enter")
        # a second writing may add to the entry of the first, so the entry is waited for, not counted
        eventually(lambda: equal((set(words) <= set(self.contents(person)), history(person)[-1]), (True, self.WRITTEN)))

    def work_in(self, person: Person) -> list[str]:
        self.locator(person).first.dblclick()
        self.write(person, WORDS)
        person.page.keyboard.press("Escape")
        return steady(person, lambda: self.contents(person))

    def work_with_mouse(self, person: Person) -> tuple[str, ...]:
        self.locator(person).first.dblclick()
        self.write(person, MORE_WORDS)
        return MORE_WORDS

    def keyboard_work(self, person: Person) -> tuple[str, ...]:
        """Enter opens it for writing; the words are taken with Enter. As a person waits for the caret, the words are
        typed once its editor has the keyboard: it opens when the box is the person's (its lock), a moment later."""
        person.page.keyboard.press("Enter")
        has_it = "() => !!document.activeElement && document.activeElement.isContentEditable"
        eventually(lambda: equal(person.page.evaluate(has_it), True))
        self.write(person, WORDS)
        return WORDS

    def try_to_change(self, person: Person) -> None:
        """What someone would try: write in it, move it with the arrow keys, delete it."""
        self.locator(person).first.dblclick()
        person.page.keyboard.type("changed")
        person.page.keyboard.press("Enter")
        self.select(person)
        person.page.keyboard.press("ArrowRight")
        person.page.keyboard.press("Delete")


class TextBox(Written):
    """A text box, made with Insert ▸ Text Box."""

    MODEL = "text"
    ADDED = "Added a text box"
    KIND = "Text box"

    def make(self, person: Person) -> None:
        insert_text_box(person)


class Shape(Written):
    """A rectangle, made with Insert ▸ Shape ▸ Rectangle: its outline is drawn, and words are written in it."""

    MODEL = "shape"
    ADDED = "Add shape"
    KIND = "Shape"

    def make(self, person: Person) -> None:
        insert_shape(person)

    def on_paper(self, printed: Printed) -> int:
        """How many outlines the drawing has: boxes larger than a line, each counted once where fill and line meet."""
        return len({tuple(round(v) for v in item) for item in printed.drawn if item[2] > 20 and item[3] > 20})


class Placed(Floating):
    """A kind whose look a person does not write (a picture, a container): what it shows is its place and size."""

    MOVE = 40  # how far a drag moves it to the side, in pixels

    def kept(self, person: Person, words: tuple[str, ...]) -> None:
        """Its changes wait for the server themselves."""

    def place(self, person: Person) -> tuple[int, int, int, int]:
        """Where it is in the document's area and how large, in screen pixels."""
        area = person.page.locator(self.area(person)).bounding_box()
        box = self.locator(person).first.bounding_box()
        return (round(box["x"] - area["x"]), round(box["y"] - area["y"]), round(box["width"]), round(box["height"]))

    def contents(self, person: Person) -> list[str]:
        x, y, w, h = self.place(person)
        return [f"at {x},{y}", f"{w} by {h}"]

    def work_with_mouse(self, person: Person) -> tuple[str, ...]:
        """Moved to the right (so that it still hangs from its paragraph) and made larger by its corner."""
        x, y, w, h = self.place(person)
        self.select(person)
        self.changes(person, lambda: drag_by(person, self.locator(person).first, self.MOVE, 0))
        self.changes(person, lambda: drag_by(person, self.corner(person), 30, 15))
        moved = self.place(person)
        assert moved[0] > x and moved[2] > w, f"it was not moved and made larger: {(x, y, w, h)} then {moved}"
        if not self.SNAPS:
            assert moved[1] == y, f"a drag to the side moved it up or down (UX-128): {(x, y, w, h)} then {moved}"
        return ()

    def corner(self, person: Person):
        """The handle at its bottom right corner, shown while it is selected: in the object, in composes."""
        return self.locator(person).first.locator("[data-handle=se]")

    def work_in(self, person: Person) -> list[str]:
        self.work_with_mouse(person)
        person.page.keyboard.press("Escape")
        return steady(person, lambda: self.contents(person))

    def keyboard_work(self, person: Person) -> tuple[str, ...]:
        """The arrows move it; there is no key that makes it larger (in any app)."""
        x = self.place(person)[0]
        self.changes(person, lambda: person.page.keyboard.press("ArrowRight"))
        eventually(lambda: equal(self.place(person)[0] > x, True))
        return ()

    def on_paper(self, printed: Printed) -> int:
        return len(printed.images)


class Picture(Placed):
    """A picture, made with Insert ▸ Image…: a gradient with its description."""

    MODEL = "image"
    ADDED = "Add image"
    KIND = "Picture"

    def make(self, person: Person) -> None:
        insert_picture(person)


class Container(Placed):
    """A LaTeX container (its scenarios skip where the server has no LaTeX); working in it is changing its source.

    It is inserted with a formula, as a person makes one, so that it is drawn: what an empty container does (nothing to
    draw, print or export) is the "LaTeX container" row of the scenarios at the end of the text (UX-107, the owner,
    2026-12-05)."""

    MODEL = "container"
    ADDED = "Add container"
    KIND = "Container"
    FIRST = r"x^2"
    SOURCE = r"x^2 + 1"
    #: Made in two of the person's steps: inserted, then its formula written (and drawn with it, UX-129). An empty
    #: container shows nothing to check, so a scenario's "I have inserted a container" is both.
    STEPS = 2

    def make(self, person: Person) -> None:
        insert_container(person)
        open_for_writing(self.locator(person).first, person.page.locator(f"{OBJECTS[person.app]} textarea"))
        self.write(person, self.FIRST)
        person.page.keyboard.press("Escape")
        eventually(lambda: equal(self.drawn_or_why(person) is not None, True), seconds=60)
        if why := self.drawn_or_why(person):
            pytest.skip(f"this server cannot draw a LaTeX container: {why}")

    def on_paper(self, printed: Printed) -> int:
        """A drawing is printed as its outlines, cut to the container's frame."""
        return printed.drawings

    def from_file(self) -> Floating:
        """An odt or a docx has no LaTeX: a container is saved as the picture last drawn from it (D464)."""
        return Picture()

    def as_in_file(self, left: list[str]) -> list[str]:
        """That picture stands where the container stood and is as large; it is a picture of its own (D464)."""
        return left[:2]

    def drawn_or_why(self, person: Person) -> str | None:
        """``""`` once it is drawn, the server's words when it could not be, ``None`` while it is being drawn."""
        face = self.locator(person).first.locator("[data-testid=container-face]")
        if face.locator("img").count():
            return ""
        said = face.inner_text().strip()
        # it could not be drawn, or this server has no tool to draw LaTeX (CI's Firefox job): test_turning_drawn's words
        state = set((face.get_attribute("class") or "").split())
        cannot = {"failed", "unavailable"} & state or re.search(r"Could not draw it|has no tool set up", said)
        return said if cannot else None

    def write(self, person: Person, source: str) -> None:
        """In its open editor: the source replaced, and Ctrl+Enter draws it."""
        editor = person.page.locator(f"{OBJECTS[person.app]} textarea")
        editor.wait_for()
        person.page.keyboard.press("Control+a")
        self.changes(person, lambda: (person.page.keyboard.type(source), person.page.keyboard.press("Control+Enter")))

    def work_in(self, person: Person) -> list[str]:
        drawn = self.picture(person)
        open_for_writing(self.locator(person).first, person.page.locator(f"{OBJECTS[person.app]} textarea"))
        self.write(person, self.SOURCE)
        person.page.keyboard.press("Escape")
        # how I left it is the new source drawn: the drawing comes after the edit (UX-129), so it is waited for too
        eventually(lambda: equal(self.picture(person) != drawn or bool(self.drawn_or_why(person)), True), seconds=60)
        return steady(person, lambda: self.contents(person))

    def picture(self, person: Person) -> str:
        """The picture its source was last drawn as (its address), ``""`` before the first drawing."""
        face = self.locator(person).first.locator("img")
        return (face.get_attribute("src") or "") if face.count() else ""

    def contents(self, person: Person) -> list[str]:
        """Its place and size, and the picture its source was drawn as."""
        face = self.locator(person).first.locator("img")
        return [*super().contents(person), face.get_attribute("src") if face.count() else ""]


def kind_named(kinds: dict[str, Kind], name: str) -> Kind:
    """The kind of ``name`` in this test file; a pilot kind the file has no class for yet skips its scenario."""
    if name not in kinds:
        pytest.skip(f"not automated yet: the {name} in this app")
    return kinds[name]


# ============================================================================================ what a scenario keeps
@dataclass
class Scene:
    """What a scenario remembers between its steps."""

    kind: Kind | None = None
    left: list[str] = field(default_factory=list)  # what the object showed when I left it
    worked: list[str] = field(default_factory=list)  # the words I typed into it, in order
    name: str = ""
    description: str = ""
    copy: Person | None = None  # the new document a file was opened as
    printed: Printed | None = None  # what the print preview showed
    cable: Cable | None = None
    undos: int = 1  # how many of my steps the next "I undo" takes back: inserting a kind may take more than one
    redos: int = 1  # and how many the next "I redo" brings back


@pytest.fixture
def scene() -> Scene:
    return Scene()


# ================================================================================================= making and working
@when(parsers.re(rf"I insert a {KIND}$"))
@given(parsers.re(rf"I have inserted a {KIND}$"))
def _insert(world, scene, kinds, kind):
    scene.kind = kind_named(kinds, kind)
    scene.kind.insert(world.ann)
    scene.undos = getattr(scene.kind, "STEPS", 1)


@when(parsers.re(rf"I insert a {KIND} and work in it$"))
@given(parsers.re(rf"I have inserted a {KIND} and worked in it$"))
def _insert_and_work(world, scene, kinds, kind):
    scene.kind = kind_named(kinds, kind)
    scene.kind.insert(world.ann)
    scene.left = scene.kind.work_in(world.ann)
    scene.worked = list(WORDS) if scene.kind.WRITES else []


def worked_with_mouse(person: Person, made: Kind) -> tuple[str, ...]:
    typed = made.work_with_mouse(person)
    made.kept(person, typed)
    for word in typed:
        assert word in made.contents(person), f"{word!r} is not in it: {made.contents(person)!r}"
    return typed


@then(parsers.re(rf"I can work in the {KIND} with the mouse$"))
def _work_with_mouse(world, scene, kinds, kind):
    scene.worked += worked_with_mouse(world.ann, kind_named(kinds, kind))


@then(parsers.re(rf"I can still work in the {KIND}$"))
def _still_work(world, kinds, kind):
    worked_with_mouse(world.ann, kind_named(kinds, kind))


# ================================================================================================= it is there once
def shown_once(person: Person, made: Kind) -> None:
    made.go_home(person)  # a workbook opens on its first sheet
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    assert_visible(person, made.locator(person).first, made.area(person))


@then(parsers.re(rf"the {KIND} is shown once$"))
def _shown(world, kinds, kind):
    shown_once(world.ann, kind_named(kinds, kind))


@then(parsers.re(rf"the {KIND} is shown once as I left it$"))
def _back_as_left(world, scene, kinds, kind):
    ann, made = world.ann, kind_named(kinds, kind)
    shown_once(ann, made)
    eventually(lambda: equal(made.contents(ann), scene.left))


@then(parsers.re(rf'the {KIND} is in the list of things I can refer to with "#" in the chat, once$'))
def _in_hash_list(world, kinds, kind):
    ann, made = world.ann, kind_named(kinds, kind)
    name = made.own_name(ann)
    equal([thing for thing in hash_list(ann) if thing[0] == made.KIND], [(made.KIND, name)])


# ================================================================================================= reload, connection
@when(parsers.re(r'I reload the page and open "(?P<name>[^"]+)" again$'))
def _reload(world, name):  # noqa: ARG001 - the document is Ann's, by its name
    world.ann.reopen()


@when("the connection to the server is lost and comes back")
def _connection_lost(world, scene):
    ann, cable = world.ann, scene.cable
    made = cable.made
    cable.pull()
    eventually(lambda: equal(cable.made > made, True), seconds=30, page=ann.page)  # it connected again
    eventually(lambda: equal(ann.page.locator(".health.open").count(), 1), seconds=30)


@when("I open the print preview")
def _open_print_preview(world, scene):
    scene.printed = print_preview(world.ann)


# ================================================================================================= history
@when("I undo")
def _undo(world, scene):
    world.ann.page.keyboard.press("Escape")  # out of the object: undo is the document's, not the words of a box
    for _ in range(scene.undos):
        undo_once(world.ann)
    scene.redos, scene.undos = scene.undos, 1


@when("I redo")
def _redo(world, scene):
    for _ in range(scene.redos):
        before = len(history(world.ann))
        world.ann.menu("Edit", "Redo")
        eventually(lambda b=before: equal(len(history(world.ann)) > b, True))
    scene.redos = 1


def undo_once(person: Person) -> None:
    """Edit ▸ Undo, and its entry in the history before the next one."""
    before = len(history(person))
    person.menu("Edit", "Undo")
    eventually(lambda: equal(len(history(person)) > before, True))


@then("the history shows one entry for adding it")
def _one_entry(world, scene):
    entries = steady(world.ann, lambda: history(world.ann))
    added = [entry for entry in entries if entry == scene.kind.ADDED or entry.startswith(scene.kind.ADDED + ":")]
    assert len(added) == 1, f"{scene.kind.ADDED!r} is not in the history once: {entries!r}"


@when(parsers.re(rf"I remove the {KIND}$"))
def _remove(world, kinds, kind):
    kind_named(kinds, kind).remove(world.ann)


# ================================================================================================= other people
@given(parsers.re(rf"Ben, an editor, has the {DOCUMENT} open as well$"))
def _ben(world):
    share_and_open(world, "Ben", "editor")


@when("Ben reloads the page")
def _ben_reloads(world):
    world.people["Ben"].reopen()


@then(parsers.re(rf"Ben sees the {KIND} once$"))
def _ben_sees(world, kinds, kind):
    shown_once(world.people["Ben"], kind_named(kinds, kind))


@given(parsers.re(rf"Cleo, a reader, has the {DOCUMENT} open$"))
def _cleo(world):
    # A reader is who may only look: the role "viewer" of the Share dialog ("May only look").
    share_and_open(world, "Cleo", "viewer")


@then(parsers.re(rf"Cleo sees the {KIND} once$"))
def _cleo_sees(world, kinds, kind):
    shown_once(world.people["Cleo"], kind_named(kinds, kind))


@then(parsers.re(rf"Cleo cannot change anything in the {KIND}$"))
def _cleo_cannot_change(world, scene, kinds, kind):
    cleo, ann, made = world.people["Cleo"], world.ann, kind_named(kinds, kind)
    made.try_to_change(cleo)
    for person in (cleo, ann):
        equal(steady(person, lambda p=person: (made.count(p), made.contents(p))), (1, scene.left))


@then(parsers.re(rf"the entries for changing a {KIND} are not offered to Cleo or are shown as unavailable$"))
def _cleo_has_no_entries(world, kinds, kind):
    cleo, made = world.people["Cleo"], kind_named(kinds, kind)
    page = cleo.page
    offered = []
    target = made.change_target(cleo)
    target.click()
    for title, entries in made.CHANGES.items():
        page.click(f'.menus .title:text-is("{title}")')
        for entry in entries:
            item = page.locator(".menus .drop [role^=menuitem]", has=page.locator(".label", has_text=entry)).first
            if item.count() and not disabled(item):
                offered.append(f"{title} ▸ {entry}")
        page.keyboard.press("Escape")
    target.click(button="right")  # its own menu, if it has one for her
    menu = page.locator("ul.menu[role=menu] > li > [role^=menuitem]")
    entries = steady(cleo, lambda: menu.evaluate_all(f"els => els.map(e => [e.innerText, ({OFF})(e)])"))
    offered += [f"its menu ▸ {label}" for label, off in entries if not off]
    page.keyboard.press("Escape")
    equal(offered, [])


# ================================================================================================= names
@then(parsers.re(rf"the {KIND} has a name$"))
def _has_name(world, scene, kinds, kind):
    ann = world.ann
    ann.page.keyboard.press("Escape")
    kind_named(kinds, kind).select(ann)
    scene.name = name_in_dialog(ann)
    assert scene.name.strip(), "Name & describe… shows no name"


@when("I give it a description")
def _describe(world, scene):
    ann = world.ann
    scene.description = "What we grow, by crop"
    scene.kind.select(ann)
    choose(ann, "Name & Describe…")
    ann.page.fill(f"{DIALOG} textarea", scene.description)
    ann.page.click(f"{DIALOG} button[type=submit]")
    ann.page.wait_for_selector(DIALOG, state="detached")


@then(parsers.re(rf"a screen reader reads the {KIND} by its name and its description$"))
def _read_aloud(world, scene, kinds, kind):
    whole = kind_named(kinds, kind).accessible(world.ann)
    # its name (not the Options… button beside it, UX-89; in a text how the words go round it may follow, BITV 1.3.1),
    # and its description as its description (UX-126); in a text where a selected object hangs follows (D1352)
    expect(whole).to_have_accessible_name(re.compile(rf"^{re.escape(scene.name)}(, .+)?$"))
    expect(whole).to_have_accessible_description(re.compile(rf"^{re.escape(scene.description)}( Hangs from .+)?$"))
