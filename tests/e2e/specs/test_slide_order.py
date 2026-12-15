"""The order of the slides, and taking a slide away: the steps of
``claudiaoffice-log/specs/creates/slide-order.feature`` (E10.1, D2221, D2222; D1536 for removing).

The four slides come from a presentation file, as a person would bring one: each named, and on "Problem" a text box and
speaker notes, so that Delete Slide has something to take away and undo something to bring back. The order is read from
what a person sees: the slide tabs under the stage, left to right.
"""

from __future__ import annotations

import io
import re
from pathlib import Path

import pytest
from conftest import Person, World, eventually
from pptx import Presentation
from pptx.util import Inches
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import SLIDE_NS, equal, history
from test_names import SLIDE_TABS
from things import OBJECTS

scenarios("../../../claudiaoffice-log/specs/creates/slide-order.feature")

#: What is on "Problem" besides its name (the Delete Slide scenario).
PROBLEM_NOTES = "Say what it costs us each month."
#: The keys of the feature in the names Playwright gives them (D2222).
KEY_NAMES = {"Ctrl": "Control", "Left": "ArrowLeft", "Right": "ArrowRight"}


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def scene() -> dict:
    """What a scenario remembers between steps: who "I" am, and how long the history was."""
    return {}


def me(world: World, scene: dict) -> Person:
    return scene.get("me") or world.ann


def slides(person: Person) -> list[str]:
    """The names on the slide tabs, left to right."""
    return person.page.eval_on_selector_all(SLIDE_TABS, "els => els.map(e => e.firstChild.textContent.trim())")


def here(person: Person) -> str:
    return person.page.eval_on_selector(f"{SLIDE_TABS}[aria-selected=true]", "e => e.firstChild.textContent.trim()")


def tab(person: Person, name: str):
    return person.page.locator(SLIDE_TABS, has_text=re.compile(f"^{re.escape(name)}")).first


def go_to(person: Person, name: str) -> None:
    tab(person, name).click()
    eventually(lambda: equal(here(person), name))


def names(listed: str) -> list[str]:
    """ "Opening", "Plan" and "Ask" → the names."""
    return re.findall(r'"([^"]+)"', listed)


def edit_menu(person: Person) -> list[str]:
    """Open the Edit menu; its entries, as they read."""
    person.page.keyboard.press("Escape")
    person.page.click('.menus .title:text-is("Edit")')
    return person.page.eval_on_selector_all(".menus .drop [role=menuitem]", "els => els.map(e => e.textContent.trim())")


def texts_on_the_slide(person: Person) -> list[str]:
    return person.page.eval_on_selector_all(
        OBJECTS["creates"], "els => els.map(e => e.querySelector('.words')?.textContent.trim() ?? '')"
    )


def notes(person: Person) -> str:
    return person.page.locator("[data-testid=notes-field]").input_value()


def _file(slide_names: list[str]) -> bytes:
    """A presentation of empty named slides; on "Problem" a text box and speaker notes."""
    deck = Presentation()
    for name in slide_names:
        slide = deck.slides.add_slide(deck.slide_layouts[6])
        slide._element.find(f"{SLIDE_NS}cSld").set("name", name)  # noqa: SLF001 (python-pptx has no setter)
        if name == "Problem":
            slide.shapes.add_textbox(Inches(1), Inches(2), Inches(6), Inches(1)).text_frame.text = "Costs are too high"
            slide.notes_slide.notes_text_frame.text = PROBLEM_NOTES
    out = io.BytesIO()
    deck.save(out)
    return out.getvalue()


def _joins(world: World, name: str, role: str) -> Person:
    person = world.join(name)
    world.ann.share(person, role)
    person.open()
    person.wait_until_open()
    eventually(lambda: equal(slides(person), slides(world.ann)))
    return person


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    world.join("Ann", "creates")


@given(parsers.re(r"it has the slides (?P<listed>.+), in that order"))
def _the_slides(world, tmp_path: Path, listed):
    person = world.ann
    target = tmp_path / "slides.pptx"
    target.write_bytes(_file(names(listed)))
    person.page.goto(person.url + "/" + person.query, wait_until="domcontentloaded")
    person.page.set_input_files("input[type=file]", str(target))
    person.page.locator("input[name=import-name]").wait_for(timeout=20000)
    person.finish_import()
    person.wait_until_open(timeout=30000)
    eventually(lambda: equal(slides(person), names(listed)))


# ------------------------------------------------------------------------------------------------- where I am
@given(parsers.parse('I am on "{name}"'))
def _i_am_on(world, scene, name):
    go_to(me(world, scene), name)


@then(parsers.parse('I am on "{name}"'))
@then(parsers.parse('I am still on "{name}"'))
def _still_on(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(here(person), name))


@then(parsers.re(r"the slides are (?P<listed>.+)"))
def _the_slides_are(world, scene, listed):
    person = me(world, scene)
    eventually(lambda: equal(slides(person), names(listed)))


# ------------------------------------------------------------------------------------------------- moving
@when(parsers.parse("I choose Edit ▸ {entry}"))
def _choose(world, scene, entry):
    person = me(world, scene)
    scene["entries"] = len(history(person))
    person.page.keyboard.press("Escape")
    person.menu("Edit", entry)


@then(parsers.parse('the history has one entry, "{words}"'))
def _one_entry(world, scene, words):
    person = me(world, scene)
    eventually(lambda: equal(len(history(person)) - scene["entries"], 1))
    assert words in history(person)[scene["entries"]], history(person)


@when("I reload the page")
def _reload(world, scene):
    me(world, scene).reopen()


@when("I undo")
def _undo(world, scene):
    person = me(world, scene)
    person.page.keyboard.press("Escape")
    person.menu("Edit", "Undo")


@when(parsers.parse('I drag the tab of "{moved}" and drop it between "{before}" and "{after}"'))
def _drag(world, scene, moved, before, after):  # noqa: ARG001 (the drop lands on the left half of the tab after)
    person = me(world, scene)
    tab(person, moved).drag_to(tab(person, after), target_position={"x": 3, "y": 8})


@when(parsers.parse("I press {keys}"))
def _press(world, scene, keys):
    person = me(world, scene)
    person.page.keyboard.press("+".join(KEY_NAMES.get(key, key) for key in keys.split("+")))


@when("I open the Edit menu")
def _open_edit(world, scene):
    scene["menu"] = edit_menu(me(world, scene))


@then(parsers.parse('"{shown}" is there, and "{not_shown}" is not'))
def _shown_and_not(scene, shown, not_shown):
    entries = [entry.lower() for entry in scene["menu"]]
    assert any(entry.startswith(shown.lower()) for entry in entries), scene["menu"]
    assert not any(entry.startswith(not_shown.lower()) for entry in entries), scene["menu"]


# ------------------------------------------------------------------------------------------------- colleagues
@given(parsers.parse('Ben, an editor, has "{document}" open'))
def _ben(world, document):  # noqa: ARG001 (the document of the scenario)
    _joins(world, "Ben", "editor")


@when(parsers.parse('I move "{name}" to the start'))
def _to_the_start(world, scene, name):
    person = me(world, scene)
    go_to(person, name)
    person.page.keyboard.press("Control+Alt+Shift+Home")


@then(parsers.re(r"Ben sees the slides (?P<listed>.+)"))
def _ben_sees(world, listed):
    ben = world.people["Ben"]
    eventually(lambda: equal(slides(ben), names(listed)))


@given(parsers.parse('Cleo, a viewer, has "{document}" open'))
def _cleo(world, document):  # noqa: ARG001
    _joins(world, "Cleo", "viewer")


@then("Cleo's Edit menu has no Move Slide entries")
def _cleo_has_no_entries(world):
    entries = edit_menu(world.people["Cleo"])
    assert not [entry for entry in entries if entry.startswith("Move Slide")], entries


@then("Cleo cannot drag a slide tab")
def _cleo_cannot_drag(world):
    page = world.people["Cleo"].page
    assert page.eval_on_selector_all(SLIDE_TABS, "els => els.map(e => e.draggable)") == [False] * 4


# ------------------------------------------------------------------------------------------------- taking away
@given(parsers.parse('"{name}" has a text box "{words}" and speaker notes'))
@then(parsers.parse('"{name}" has its text box "{words}" and its speaker notes'))
def _has_box_and_notes(world, scene, name, words):
    person = me(world, scene)
    go_to(person, name)
    eventually(lambda: equal(texts_on_the_slide(person), [words]))
    eventually(lambda: equal(notes(person), PROBLEM_NOTES))


@given("a presentation with one slide")
def _one_slide(world, scene):
    person = me(world, scene)
    while len(slides(person)) > 1:
        left = len(slides(person))
        person.page.keyboard.press("Escape")
        person.menu("Edit", "Delete Slide")
        eventually(lambda left=left: equal(len(slides(person)), left - 1))


@then("its Edit menu has no Delete Slide")
def _no_delete(world, scene):
    entries = edit_menu(me(world, scene))
    assert not [entry for entry in entries if entry.startswith("Delete Slide")], entries
