"""What every object in a computes workbook must do: the steps of
``claudiaoffice-log/specs/invariants/objects-in-computes.feature`` (the composes invariants, for computes). The
scenarios are written once and run for each kind of object in their ``Examples``.

The steps every app shares are in ``objects_shared.py``, those of a slide in ``objects_on_slides.py``; here are those of
a workbook: where the object is (``<where>``: on a sheet with its top left corner at a cell, or on a slide tab), the
cells around it, the tabs, the files of a workbook. A picture and a container lie on a sheet; a text box and a shape
on a slide tab, which is drawn as a creates slide is.

A slide tab is made as a person makes one in computes, from a chart shown as a slide (E6.31, D1475): the Background's
slide tab "Board" holds a chart of A1:A3 besides what a scenario puts on it.
"""

from __future__ import annotations

import re
from dataclasses import dataclass

import pytest
from conftest import Person, World, _web_server, eventually, steady
from objects_on_slides import *  # noqa: F403 - the steps of a slide are fixtures too
from objects_on_slides import SlideShape, SlideTextBox, show_tab, shown_tab, tab_names
from objects_shared import *  # noqa: F403 - the shared steps are fixtures, which pytest finds in this module
from objects_shared import (
    DIALOG,
    KIND,
    WORDS,
    Cable,
    Container,
    Picture,
    Printed,
    Scene,
    close_print_preview,
    download_and_open,
    equal,
    hash_list,
    print_preview,
)
from pytest_bdd import given, parsers, scenarios, then, when
from test_names import choose
from things import latin_modern

scenarios("../../../claudiaoffice-log/specs/invariants/objects-in-computes.feature")

NAME_BOX = ".formulaRow input.name"
SHEET_OBJECTS = ".viewport .object[data-object]"
SLIDE = "[data-testid=slide]"
FORMATS = {"OpenDocument": "ods", "Excel": "xlsx"}
NAME = '(?P<name>[^"]+)'
#: ``<where>`` of the Examples: at a cell of a sheet, or on a slide tab.
WHERE = r'(?P<where>at (?P<cell>[A-Z]+[0-9]+) on "(?P<sheet>[^"]+)"|on "(?P<tab>[^"]+)")'
NUMBERS = {"A1": "4", "A2": "8", "A3": "15"}


@pytest.fixture(scope="module")
def suite(tmp_path_factory):
    """The server of all three apps, given Latin Modern when this computer's TeX has it, so that a container can be
    drawn."""
    yield from _web_server(*latin_modern(tmp_path_factory.mktemp("lm")))


@pytest.fixture
def world(suite_world: World) -> World:
    return suite_world


# ================================================================================================= the kinds on a sheet
class OnSheet:
    """What a kind does differently on a sheet: it is found among the sheet's objects by what it holds (a sheet's object
    says no kind), its handles are on a frame of their own, and the keyboard's object is the selected one."""

    HOLDS = ""  # what an object of the kind holds, as a selector
    home: str | None = None  # the sheet it was put on

    def go_home(self, person: Person) -> None:
        if self.home and shown_tab(person) != self.home:
            show_tab(person, self.home)

    def enter_with_keyboard(self, person: Person) -> None:
        """Edit ▸ Select Next Object (D1740): with none selected, the sheet's object in front. A sheet has no words
        that Tab could walk from."""
        person.page.keyboard.press("Control+Alt+PageDown")
        eventually(lambda: equal(self.inside(person), True))

    def locator(self, person: Person):
        return person.page.locator(f"{SHEET_OBJECTS}:has({self.HOLDS})")

    def corner(self, person: Person):
        return person.page.locator("[data-testid=object-frame] [data-handle=se]")

    def inside(self, person: Person) -> bool:
        return "selected" in (self.locator(person).first.get_attribute("class") or "").split()

    def leave_with_keyboard(self, person: Person) -> None:
        person.page.keyboard.press("Escape")


class SheetPicture(OnSheet, Picture):
    HOLDS = "> img"
    SNAPS = True  # a sheet puts an object's corner on the nearest cell
    MOVE = 120  # a drag puts its corner in another cell: farther than a column is wide (SheetGrid.vue)


class SheetContainer(OnSheet, Container):
    HOLDS = "[data-testid=container-face], textarea"
    SNAPS = True
    MOVE = 120  # a drag puts its corner in another cell: farther than a column is wide (SheetGrid.vue)

    def drawn_or_why(self, person: Person) -> str | None:
        face = self.locator(person).first.locator("[data-testid=container-face]")
        return super().drawn_or_why(person) if face.count() else None


KINDS = {"picture": SheetPicture(), "container": SheetContainer(), "text box": SlideTextBox(), "shape": SlideShape()}


@pytest.fixture
def kinds() -> dict:
    for made in KINDS.values():
        made.pinned = made.pinned_in = made.home = None  # a scenario follows only the object it made itself
    return KINDS


@dataclass
class ComputesScene(Scene):
    """What a computes scenario remembers besides: where the object is, the text box laid over it."""

    where: str = ""  # the tab the object is on
    over: str = ""  # the id of the text box laid over the object (objects_on_slides.py)


@pytest.fixture
def scene() -> ComputesScene:
    return ComputesScene()


# ================================================================================================= reading the page
def cell(person: Person, name: str):
    """The cell called ``name`` (A1) of the sheet shown, as the grid draws it (``…-r0c0``, grid-a11y.ts)."""
    letters, digits = re.fullmatch(r"([A-Z]+)([0-9]+)", name).groups()
    col = 0
    for letter in letters:
        col = col * 26 + ord(letter) - ord("A") + 1
    return person.page.locator(f'[role=grid] [id$="-r{int(digits) - 1}c{col - 1}"]')


def cell_corner(person: Person, name: str) -> tuple[float, float]:
    """Where the cell called ``name`` (B5) starts on the screen: below its column's heading, right of its row's. A blank
    cell other than the active one is not an element of the grid (SheetGrid.vue), so its place is read from the
    headings, as a person reads it."""
    letters, digits = re.fullmatch(r"([A-Z]+)([0-9]+)", name).groups()
    page = person.page
    column = page.locator("[role=grid] .colhead").filter(has_text=re.compile(rf"^{letters}$")).first.bounding_box()
    row = page.locator("[role=grid] .rowhead").filter(has_text=re.compile(rf"^{digits}$")).first.bounding_box()
    return column["x"], row["y"]


def go_to(person: Person, where: str) -> None:
    """Type a cell into the name box, as a person goes somewhere on the sheet shown."""
    box = person.page.locator(NAME_BOX)
    box.fill(where)
    box.press("Enter")


def type_cells(person: Person, cells: dict[str, str]) -> None:
    for where, words in cells.items():
        go_to(person, where)
        person.page.keyboard.type(words)
        person.page.keyboard.press("Enter")
    for where, words in cells.items():
        eventually(lambda where=where, words=words: equal(cell(person, where).inner_text().strip(), words))


#: What the print of the Background already has of a kind (the chart of "Board" is drawn as boxes, as a shape is),
#: by kind: the Background is the same in every scenario, so it is printed once, before the first such insert.
ON_PAPER_BEFORE: dict[str, int] = {}


def on_paper(made, printed: Printed) -> int | None:
    """How many of the kind the print has, above what the Background's print has of it."""
    count = made.on_paper(printed)
    return None if count is None else count - ON_PAPER_BEFORE.get(made.KIND, 0)


def put(person: Person, scene: ComputesScene, made, where: dict) -> None:
    """Go where the object goes (the tab, and on a sheet the cell), and insert it there."""
    scene.where = made.home = where["sheet"] or where["tab"]
    show_tab(person, scene.where)
    # the print is of the tab shown; only "Board" has something of the Background on it
    if where["tab"] and made.KIND not in ON_PAPER_BEFORE and made.on_paper(Printed([], [])) is not None:
        ON_PAPER_BEFORE[made.KIND] = made.on_paper(print_preview(person)) or 0
        close_print_preview(person)
    if where["cell"]:
        go_to(person, where["cell"])
    made.insert(person)


def once_where(person: Person, made, where: dict) -> None:
    """The object is on its tab once, and on a sheet with its top left corner at its cell."""
    tab = where["sheet"] or where["tab"]
    if shown_tab(person) != tab:
        show_tab(person, tab)
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    box = made.locator(person).first.bounding_box()
    assert box and box["width"] > 8 and box["height"] > 8, f"it has no size: {box}"
    if where["cell"]:
        x, y = cell_corner(person, where["cell"])
        near = abs(box["x"] - x) <= 2 and abs(box["y"] - y) <= 2
        assert near, f"its top left corner is not at {where['cell']} ({x}, {y}): {box}"


# ================================================================================================= background
@given('a new computes workbook "budget" in which I am Ann, an owner')
def _new_workbook(world, scene):
    ann = world.join("Ann", "computes")
    scene.cable = Cable(ann)
    ann.create()


@given(parsers.parse('the sheet "{sheet}" has the numbers 4, 8 and 15 in A1:A3'))
def _numbers(world, sheet):  # noqa: ARG001 - the sheet a new workbook shows
    type_cells(world.ann, NUMBERS)


@given(parsers.re(rf'the workbook has a slide tab "{NAME}" after "(?P<after>[^"]+)"$'))
def _slide_tab(world, name, after):
    """A chart of A1:A3 shown as a slide, as a person makes a slide tab in computes (E6.31)."""
    ann = world.ann
    go_to(ann, "A1:A3")
    ann.menu("Insert", "Chart…")
    panel = ann.page.locator(".chart-panel")
    panel.get_by_role("radio", name="A slide").check()
    panel.get_by_label("Name of the chart").fill(f"{name} chart")  # a name is one thing's only (D1475): the tab's
    panel.locator("button[type=submit]:enabled").click()
    ann.page.wait_for_selector(".chart-panel >> text=Show as", state="detached")
    # the slide tab is called "Slide 1", not after its chart: it is named as any tab is, with Edit ▸ Rename Sheet…
    eventually(lambda: equal(len(tab_names(ann)[tab_names(ann).index(after) + 1 :][:1]), 1))
    show_tab(ann, tab_names(ann)[tab_names(ann).index(after) + 1])
    ann.menu("Edit", "Rename Sheet…")
    field = ann.page.locator(f"{DIALOG} input").first
    field.fill(name)
    field.press("Enter")
    ann.page.wait_for_selector(DIALOG, state="detached")
    eventually(lambda: equal(tab_names(ann)[tab_names(ann).index(after) + 1 :][:1], [name]))
    show_tab(ann, after)


# ================================================================================================= making and working
@when(parsers.re(rf"I insert a {KIND} {WHERE}$"))
@given(parsers.re(rf"I have inserted a {KIND} {WHERE}$"))
def _insert_at(world, scene, kinds, kind, where, cell, sheet, tab):
    scene.kind = kinds[kind]
    put(world.ann, scene, scene.kind, {"cell": cell, "sheet": sheet, "tab": tab})
    scene.undos = getattr(scene.kind, "STEPS", 1)


@when(parsers.re(rf"I insert a {KIND} {WHERE} and work in it$"))
@given(parsers.re(rf"I have inserted a {KIND} {WHERE} and worked in it$"))
def _insert_and_work_at(world, scene, kinds, kind, where, cell, sheet, tab):
    scene.kind = kinds[kind]
    put(world.ann, scene, scene.kind, {"cell": cell, "sheet": sheet, "tab": tab})
    scene.left = scene.kind.work_in(world.ann)
    scene.worked = list(WORDS) if scene.kind.WRITES else []


@then(parsers.re(rf"what I did is shown in the {KIND} and nowhere else in the workbook$"))
def _only_there(world, scene, kinds, kind):
    ann, made = world.ann, kinds[kind]
    shown = steady(ann, lambda: made.contents(ann))
    for word in scene.worked:
        assert shown.count(word) == 1, f"{word!r} is in it {shown.count(word)} times: {shown!r}"
    equal(steady(ann, lambda: made.count(ann)), 1)
    here = shown_tab(ann)
    for other in tab_names(ann):
        if other != here:
            show_tab(ann, other)
            equal(steady(ann, lambda: made.count(ann)), 0)
            if scene.worked and ann.page.locator(SLIDE).count():
                words = ann.page.locator(SLIDE).inner_text()
                equal([word for word in scene.worked if word in words], [])
    show_tab(ann, here)


# ================================================================================================= it is there once
@then(parsers.re(rf"the {KIND} is shown once, {WHERE}$"))
def _once_at(world, kinds, kind, where, cell, sheet, tab):
    once_where(world.ann, kinds[kind], {"cell": cell, "sheet": sheet, "tab": tab})


@then(parsers.re(rf"the {KIND} is shown once, {WHERE}, as I left it$"))
def _once_at_as_left(world, scene, kinds, kind, where, cell, sheet, tab):
    ann, made = world.ann, kinds[kind]
    once_where(ann, made, {"cell": cell, "sheet": sheet, "tab": tab})
    eventually(lambda: equal(made.contents(ann), scene.left))


@then(parsers.re(rf"the {KIND} is shown once, {WHERE}, and on no other tab$"))
def _once_here_only(world, kinds, kind, where, cell, sheet, tab):
    ann, made = world.ann, kinds[kind]
    once_where(ann, made, {"cell": cell, "sheet": sheet, "tab": tab})
    here = shown_tab(ann)
    for other in tab_names(ann):
        if other != here:
            show_tab(ann, other)
            equal(steady(ann, lambda: made.count(ann)), 0)
    show_tab(ann, here)


@then("the cells A1:A3 are as they were")
def _cells_as_they_were(world):
    ann = world.ann
    if shown_tab(ann) != "Sheet1":
        show_tab(ann, "Sheet1")
    equal({name: cell(ann, name).inner_text().strip() for name in NUMBERS}, NUMBERS)


@when("I go to another tab and back")
def _another_tab_and_back(world):
    ann = world.ann
    here = shown_tab(ann)
    show_tab(ann, next(name for name in tab_names(ann) if name != here))
    show_tab(ann, here)


@then(parsers.re(rf"the {KIND} is shown once on the pages$"))
def _once_on_paper(scene, kinds, kind):
    made, printed = kinds[kind], scene.printed
    if on_paper(made, printed) is not None:
        equal(on_paper(made, printed), 1)
    equal({word: len(printed.where(word)) for word in scene.worked}, dict.fromkeys(scene.worked, 1))


@when(parsers.parse('I type 16 into A4 and "Total" into B4'))
def _type_around(world):
    type_cells(world.ann, {"A4": "16", "B4": "Total"})


# ================================================================================================= history
def none_in_workbook(person: Person, made) -> None:
    here = shown_tab(person)
    for name in tab_names(person):
        show_tab(person, name)
        eventually(lambda: equal(made.count(person), 0))
        equal(steady(person, lambda: made.count(person)), 0)
    show_tab(person, here)


@then(parsers.re(rf"there is no {KIND} in the workbook$"))
def _none(world, kinds, kind):
    none_in_workbook(world.ann, kinds[kind])


@then(parsers.re(rf'there is no {KIND} in the workbook, in the "#" list, or in the print preview$'))
def _gone_everywhere(world, scene, kinds, kind):
    ann, made = world.ann, kinds[kind]
    none_in_workbook(ann, made)
    equal([thing for thing in hash_list(ann) if thing[0] == made.KIND], [])
    printed = print_preview(ann)
    close_print_preview(ann)
    equal(on_paper(made, printed) or 0, 0)
    equal([word for word in scene.worked if printed.where(word)], [])


# ================================================================================================= other people
@then(parsers.re(rf"Ben sees the {KIND} once, {WHERE}, as I left it$"))
def _ben_sees_as_left(world, scene, kinds, kind, where, cell, sheet, tab):
    ben, made = world.people["Ben"], kinds[kind]
    once_where(ben, made, {"cell": None, "sheet": sheet, "tab": tab})  # its cell is where I left it, below
    eventually(lambda: equal(made.contents(ben), scene.left))


# ================================================================================================= names
@then("that name is different from the name of every other thing in the workbook, the tabs included")
def _name_is_its_own(world, scene):
    ann = world.ann
    offered = [name for _, name in hash_list(ann)]
    equal(offered.count(scene.name), 1)  # its own entry
    others = [name for name in offered if name != scene.name] + tab_names(ann)
    assert scene.name not in others, f"{scene.name!r} is also the name of another thing: {others!r}"


# ================================================================================================= files
@given(parsers.re(rf'I have inserted a {KIND} {WHERE}, worked in it and given it the name "{NAME}"$'))
def _inserted_worked_named(world, scene, kinds, kind, name, where, cell, sheet, tab):
    ann = world.ann
    scene.kind = kinds[kind]
    put(ann, scene, scene.kind, {"cell": cell, "sheet": sheet, "tab": tab})
    scene.left = scene.kind.work_in(ann)
    scene.kind.select(ann)
    choose(ann, "Name & Describe…")
    ann.page.locator(f"{DIALOG} input[type=text]").fill(name)
    ann.page.click(f"{DIALOG} button[type=submit]")
    ann.page.wait_for_selector(DIALOG, state="detached")
    scene.name = name


@when(parsers.parse("I download the workbook as {format} and open that file as a new workbook"))
def _download_and_open(world, scene, format, tmp_path):  # noqa: A002 - the word of the step
    scene.copy = download_and_open(world, FORMATS[format], tmp_path)


@then(parsers.re(rf'the new workbook has the {KIND} once, {WHERE}, as I left it, called "{NAME}"$'))
def _copy_has_it(scene, kinds, kind, name, where, cell, sheet, tab):
    made, copy = kinds[kind], scene.copy
    back = made.from_file()
    if back is not made and isinstance(made, SheetContainer):
        back = KINDS["picture"]  # a container is kept as the picture last drawn from it (D464)
    once_where(copy, back, {"cell": None, "sheet": sheet, "tab": tab})  # its cell is where I left it, below
    left = made.as_in_file(scene.left)
    cut = len(left) if back is not made else None  # another kind shows more than what it kept of this one
    eventually(lambda: equal(back.contents(copy)[:cut], left))
    equal(back.own_name(copy), name)
