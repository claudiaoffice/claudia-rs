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
from playwright.sync_api import expect
from pytest_bdd import given, parsers, then, when
from test_names import choose
from things import AREA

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


def assert_visible(person: Person, locator) -> None:
    """It has a size and lies inside the document's area (the "always" check 3 of the specs README)."""
    area = person.page.locator(AREA[person.app]).bounding_box()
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

    def where(self, word: str) -> list[float]:
        return [y for words, y in self.words if words == word]

    def between(self, top: str, bottom: str) -> list[tuple[float, float, float, float]]:
        """What is drawn below the line of ``top`` and above the line of ``bottom`` (on one page, as in these tests)."""
        (upper,), (lower,) = self.where(top), self.where(bottom)
        return [item for item in self.drawn if upper < item[1] < lower]


def print_preview(person: Person) -> Printed:
    """File ▸ Print…, and what its pages show once they stopped changing."""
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
                          return [b.x, b.y, b.width, b.height] }) }))""",
        ),
    )
    return Printed([tuple(w) for one in pages for w in one["words"]], [tuple(d) for one in pages for d in one["drawn"]])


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

    SELECTOR: str  # the object on the page
    ADDED: str  # how the history speaks of adding one
    KIND: str  # how the # list says what a thing is
    CHANGES: dict[str, tuple[str, ...]]  # the menu bar's entries that change one, by menu

    def count(self, person: Person) -> int: ...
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

    def times_on_paper(self, drawn: list[tuple[float, float, float, float]]) -> int: ...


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


@pytest.fixture
def scene() -> Scene:
    return Scene()


# ================================================================================================= making and working
@when(parsers.re(rf"I insert a {KIND}$"))
@given(parsers.re(rf"I have inserted a {KIND}$"))
def _insert(world, scene, kinds, kind):
    scene.kind = kind_named(kinds, kind)
    scene.kind.insert(world.ann)


@when(parsers.re(rf"I insert a {KIND} and work in it$"))
@given(parsers.re(rf"I have inserted a {KIND} and worked in it$"))
def _insert_and_work(world, scene, kinds, kind):
    scene.kind = kind_named(kinds, kind)
    scene.kind.insert(world.ann)
    scene.left = scene.kind.work_in(world.ann)
    scene.worked = list(WORDS)


def worked_with_mouse(person: Person, made: Kind) -> tuple[str, ...]:
    typed = made.work_with_mouse(person)
    wait_for_entries(person, typed)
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
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    assert_visible(person, person.page.locator(made.SELECTOR))


@then(parsers.re(rf"the {KIND} is shown once$"))
def _shown(world, kinds, kind):
    shown_once(world.ann, kind_named(kinds, kind))


@then(parsers.re(rf"the {KIND} is shown once as I left it$"))
def _back_as_left(world, scene, kinds, kind):
    ann, made = world.ann, kind_named(kinds, kind)
    shown_once(ann, made)
    eventually(lambda: equal(made.contents(ann), scene.left))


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
def _undo(world):
    world.ann.page.keyboard.press("Escape")  # out of the object: undo is the document's, not the words of a box
    world.ann.menu("Edit", "Undo")


@when("I redo")
def _redo(world):
    world.ann.menu("Edit", "Redo")


@then("the history shows one entry for adding it")
def _one_entry(world, scene):
    equal(steady(world.ann, lambda: history(world.ann)).count(scene.kind.ADDED), 1)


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
    # its name and nothing else (not the Options… button beside it, UX-89), and its description as its description
    expect(whole).to_have_accessible_name(scene.name)
    expect(whole).to_have_accessible_description(scene.description)
