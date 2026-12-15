"""Pinning and sharing a note in computes and creates: steps of
``claudiaoffice-log/specs/workflow/scrapbook-in-sheets-and-slides.feature`` (E16.7, D2102).

computes cannot remove a sheet yet, so "When I remove the second sheet" has no step: that scenario skips, with its
words, until it can.
"""

from __future__ import annotations

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from test_scrapbook import (
    _assert,
    _jotted,
    _lost,
    _my_edit,
    _new,
    history_authors,
    jot,
    open_scrapbook,
    rows,
)

scenarios("../../../claudiaoffice-log/specs/workflow/scrapbook-in-sheets-and-slides.feature")


@pytest.fixture
def world(suite_world: World) -> World:
    """computes and creates: every scenario runs on the server of all three apps."""
    return suite_world


PANEL = "[data-testid=scrapbook-panel]"
ROW = "[data-testid=scrapbook-row]"
CARD = "[data-testid=scrapbook-card]"
SHEET_TABS = ".foot [role=tablist] [role=tab]"
NAME_BOX = ".formulaRow input.name"
CELL_TEXT = ".formulaRow input.text"
SLIDE_TABS = "[role=tablist][aria-label=slides] [role=tab]"
OBJECTS = "[data-testid=slide] .obj"


# -- helpers ---------------------------------------------------------------------------------------------------------
def only_row(person: Person):
    return person.page.locator(f"{PANEL} {ROW}").first


def open_note(person: Person) -> None:
    open_scrapbook(person)
    if person.page.locator(CARD).count() == 0:
        only_row(person).click()
    person.page.locator(CARD).wait_for()


def places(person: Person) -> list[str]:
    return [p.strip() for p in person.page.locator(f"{CARD} .place .grow").all_inner_texts()]


def go_to(person: Person, where: str) -> None:
    """Type a cell or a range into the name box, as a person goes somewhere on the sheet shown."""
    box = person.page.locator(NAME_BOX)
    box.fill(where)
    box.press("Enter")


def sheet_tab(person: Person, name: str):
    return person.page.locator(SHEET_TABS, has_text=name).first


def pin_here(person: Person) -> None:
    before = len(places(person))
    person.page.keyboard.press("Alt+p")
    eventually(lambda: _assert(len(places(person)) == before + 1, places(person)))


def new_text_box(person: Person) -> None:
    before = person.page.locator(OBJECTS).count()
    person.menu("Insert", "Text Box")
    eventually(lambda: _assert(person.page.locator(OBJECTS).count() == before + 1, "no new text box"))
    person.page.keyboard.press("Escape")


def let_go(person: Person) -> None:
    """Select nothing: a press on the slide where nothing lies, its bottom right corner."""
    slide = person.page.locator("[data-testid=slide]").bounding_box()
    assert slide
    person.page.mouse.click(slide["x"] + slide["width"] - 10, slide["y"] + slide["height"] - 10)


def select_box(person: Person) -> None:
    let_go(person)
    person.page.locator(OBJECTS).first.click()
    eventually(lambda: _assert(person.page.locator(f"{OBJECTS}.selected").count() == 1, "the box is not selected"))


# -- steps of the scrapbook's own feature, registered here too (pytest-bdd keeps a step to the file it is written in)
@given(parsers.parse("a new {app} document in which I am Ann, an owner"))
def _new_here(world: World, app: str):
    _new(world, app)


@given(parsers.re(r'I have jotted "(?P<text>[^"]+)"$'))
def _jotted_here(world: World, text: str):
    _jotted(world, text)


@then("its place says it is lost")
def _lost_here(world: World):
    _lost(world)


@then("the history shows it as my edit")
def _my_edit_here(world: World):
    _my_edit(world)


# -- shared steps of this feature ------------------------------------------------------------------------------------
@given("the note is selected in the scrapbook")
def _selected(world: World):
    open_note(world.ann)


@when("I open the note and press Go beside its place")
def _go(world: World):
    open_note(world.ann)
    world.ann.page.locator(CARD).get_by_role("button", name="Go").click()


@when("I open the note")
def _open(world: World):
    open_note(world.ann)


@then("the note is still there")
def _still(world: World):
    assert rows(world.ann), "the note is gone"


@when("I open the note and choose Share into document")
def _share(world: World):
    world.entries_before = len(history_authors(world.ann))
    open_note(world.ann)
    world.ann.page.locator(CARD).get_by_role("button", name="Share into document").click()


# -- computes --------------------------------------------------------------------------------------------------------
@given("a new computes document in which I am Ann, an owner, with two sheets")
def _two_sheets(world: World):
    ann = world.join("Ann", "computes")
    ann.create()
    ann.page.click(".foot .add")  # a new sheet is named as it is made
    field = ann.page.locator(".modal input")
    field.fill("Tariffs")
    field.press("Enter")
    sheet_tab(ann, "Tariffs").wait_for()
    sheet_tab(ann, "Sheet1").click()


@given(parsers.parse('my note "{note}" is pinned to D2 to D9 of the second sheet'))
def _pinned_range(world: World, note: str):
    ann = world.ann
    jot(ann, note)
    sheet_tab(ann, "Tariffs").click()
    go_to(ann, "D2:D9")
    open_note(ann)
    pin_here(ann)


@given("the first sheet is on show")
def _first_sheet(world: World):
    sheet_tab(world.ann, "Sheet1").click()
    eventually(lambda: _assert(sheet_tab(world.ann, "Sheet1").get_attribute("aria-selected") == "true", "Sheet1"))


@when("I select B2 to C4 and press Alt+P")
def _select_and_pin(world: World):
    go_to(world.ann, "B2:C4")
    pin_here(world.ann)


@then(parsers.parse('the note\'s card shows its place as "{place}"'))
def _place_is(world: World, place: str):
    eventually(lambda: _assert(place in places(world.ann), places(world.ann)))


@then("the second sheet is on show with D2 to D9 selected")
def _range_shown(world: World):
    ann = world.ann
    eventually(lambda: _assert(sheet_tab(ann, "Tariffs").get_attribute("aria-selected") == "true", "not on Tariffs"))
    eventually(
        lambda: _assert(ann.page.locator(NAME_BOX).input_value() == "D2:D9", ann.page.locator(NAME_BOX).input_value())
    )


@given(parsers.parse('I have jotted a note of the two lines "{one}" and "{two}"'))
def _two_lines(world: World, one: str, two: str):
    open_scrapbook(world.ann)
    field = world.ann.page.locator("[data-testid=scrapbook-jot]")
    field.fill(f"{one}\n{two}")
    field.press("Enter")
    eventually(lambda: _assert(one in rows(world.ann), rows(world.ann)))


@given(parsers.parse("{cell} is selected"))
def _cell_selected(world: World, cell: str):
    go_to(world.ann, cell)


@then(parsers.parse('{one} holds "{first}" and {two} holds "{second}"'))
def _cells_hold(world: World, one: str, first: str, two: str, second: str):
    ann = world.ann

    def holds(cell: str, words: str) -> None:
        go_to(ann, cell)
        eventually(
            lambda: _assert(
                ann.page.locator(CELL_TEXT).input_value() == words, ann.page.locator(CELL_TEXT).input_value()
            )
        )

    holds(one, first)
    holds(two, second)


# -- creates ---------------------------------------------------------------------------------------------------------
@given("a new creates document in which I am Ann, an owner, with a text box on the first slide")
def _box_first(world: World):
    world.join("Ann", "creates").create()
    new_text_box(world.ann)


@given("a new creates document in which I am Ann, an owner, with a text box on the second slide")
def _box_second(world: World):
    ann = world.join("Ann", "creates")
    ann.create()
    ann.page.locator("[data-testid=slide]").click()
    ann.page.keyboard.press("Control+m")
    eventually(lambda: _assert(ann.page.locator(SLIDE_TABS).count() == 2, "no second slide"))
    ann.page.locator(SLIDE_TABS).nth(1).click()
    new_text_box(ann)


@given(parsers.parse('my note "{note}" is pinned to that text box'))
def _pinned_box(world: World, note: str):
    ann = world.ann
    jot(ann, note)
    open_note(ann)
    select_box(ann)
    pin_here(ann)


@given("the first slide is on show")
def _first_slide(world: World):
    world.ann.page.locator(SLIDE_TABS).first.click()
    eventually(lambda: _assert(world.ann.page.locator(OBJECTS).count() == 0, "the first slide has objects"))


@when("I select the text box and press Alt+P")
def _box_and_pin(world: World):
    select_box(world.ann)
    pin_here(world.ann)


@then("the note's card shows its place as the text box on slide 1")
def _box_place(world: World):
    eventually(lambda: _assert(any(p.startswith("Slide 1 · ") for p in places(world.ann)), places(world.ann)))


@when("I select nothing on the slide and press Alt+P")
def _nothing_and_pin(world: World):
    let_go(world.ann)
    pin_here(world.ann)


@then("the note's card shows a second place, slide 1")
def _slide_place(world: World):
    eventually(lambda: _assert(len(places(world.ann)) == 2 and "Slide 1" in places(world.ann), places(world.ann)))


@then("the second slide is on show with the text box selected")
def _box_shown(world: World):
    page = world.ann.page
    eventually(
        lambda: _assert(page.locator(SLIDE_TABS).nth(1).get_attribute("aria-selected") == "true", "not on slide 2")
    )
    eventually(lambda: _assert(page.locator(f"{OBJECTS}.selected").count() == 1, "the box is not selected"))


@when("I delete the text box")
def _delete_box(world: World):
    select_box(world.ann)
    world.ann.page.keyboard.press("Delete")
    eventually(lambda: _assert(world.ann.page.locator(OBJECTS).count() == 0, "the box is still there"))


@then(parsers.parse('the slide on show has a new text box that says "{words}"'))
def _new_box(world: World, words: str):
    boxes = world.ann.page.locator(OBJECTS, has_text=words)
    eventually(lambda: _assert(boxes.count() == 1, f"{boxes.count()} boxes say it"))
