"""Several objects at once, and groups of objects: the steps of ``claudiaoffice-log/specs/creates/groups.feature``
(E10.34, D1745 to D1751).

The three shapes come from a presentation file, as `slide_objects.py` makes them: "Head" in front, "Arm" behind it and
"Body" at the back. Where an object is, is read from the page, in slide units (the slide is 1600 units wide).
"""

from __future__ import annotations

import re

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import Shapes, equal, front_first, history, notices, selected, shape_of

scenarios("../../../claudiaoffice-log/specs/creates/groups.feature")

SLIDE = "[data-testid=slide]"
SLIDE_UNITS = 1600


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def scene() -> dict:
    """What a scenario remembers between steps: the shapes, where they were, and how long the history was."""
    return {}


def _scale(person: Person) -> float:
    """Screen pixels per slide unit."""
    box = person.page.locator(SLIDE).bounding_box()
    assert box
    return box["width"] / SLIDE_UNITS


def _left(person: Person, name: str) -> float:
    """Where the left edge of ``name`` is, in slide units from the slide's left edge."""
    box, slide = shape_of(person, name).bounding_box(), person.page.locator(SLIDE).bounding_box()
    assert box and slide
    return (box["x"] - slide["x"]) / _scale(person)


def _remember(person: Person, scene: dict) -> None:
    scene["entries"] = len(history(person))
    scene["left"] = {name: _left(person, name) for name in scene["shapes"].names}


def _choose_both(person: Person, scene: dict, first: str, second: str) -> None:
    scene["shapes"].select(person, first)
    scene["shapes"].press_on(person, second, shift=True)
    eventually(lambda: equal(sorted(selected(person)), sorted([first, second])))


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    world.join("Ann", "creates")


THREE = 'on its slide "{slide}" lie the shapes "{a}", "{b}" and "{c}", from the front, overlapping at one spot'


@given(parsers.parse(THREE))
def _three_shapes(world, scene, tmp_path, slide, a, b, c):
    scene["shapes"] = Shapes([c, b, a])
    scene["shapes"].bring_in(world.ann, slide, tmp_path)
    _remember(world.ann, scene)


# ----------------------------------------------------------------------------------- several objects at once
@given(parsers.parse('"{name}" is selected'))
def _one_selected(world, scene, name):
    scene["shapes"].select(world.ann, name)


@given(parsers.parse('"{first}" and "{second}" are selected'))
@given(parsers.parse('I have selected "{first}" and "{second}"'))
def _two_selected(world, scene, first, second):
    _choose_both(world.ann, scene, first, second)
    _remember(world.ann, scene)


@when(parsers.parse('I press "{name}" with Shift held'))
def _shift_press(world, scene, name):
    scene["shapes"].press_on(world.ann, name, shift=True)


@then(parsers.parse('"{first}" and "{second}" are both selected'))
def _both_selected(world, first, second):
    eventually(lambda: equal(sorted(selected(world.ann)), sorted([first, second])))


@when(parsers.parse('I drag "{name}" {units:d} units to the right'))
def _drag(world, scene, name, units):
    ann = world.ann
    _remember(ann, scene)
    box = shape_of(ann, name).bounding_box()
    assert box
    across, down = scene["shapes"].corner[name]
    x = box["x"] + (6 if across == "left" else box["width"] - 6)
    y = box["y"] + (6 if down == "top" else box["height"] - 6)
    ann.page.mouse.move(x, y)
    ann.page.mouse.down()
    ann.page.mouse.move(x + units * _scale(ann), y, steps=8)
    ann.page.mouse.up()


MOVED_AS_ONE = '"{first}" and "{second}" have both moved {units:d} units to the right, as one entry in the history'


@then(parsers.parse(MOVED_AS_ONE))
def _moved_as_one(world, scene, first, second, units):
    ann = world.ann

    def moved() -> None:
        for name in (first, second):
            assert abs(_left(ann, name) - scene["left"][name] - units) < 2, (name, _left(ann, name), scene["left"])

    eventually(moved)
    assert len(history(ann)) - scene["entries"] == 1, history(ann)


@when("I press Delete")
def _delete(world):
    world.ann.page.keyboard.press("Delete")


@then(parsers.parse('only "{name}" is left on the slide, and the history has one entry for it'))
def _only_left(world, scene, name):
    eventually(lambda: equal(front_first(world.ann), [name]))
    assert len(history(world.ann)) - scene["entries"] == 1, history(world.ann)


@when("I undo")
def _undo(world):
    world.ann.page.keyboard.press("Escape")
    world.ann.menu("Edit", "Undo")


@then(parsers.parse('"{a}", "{b}" and "{c}" are back, in their order'))
def _back_in_order(world, a, b, c):
    eventually(lambda: equal(front_first(world.ann), [a, b, c]))


@when(parsers.parse('I drag a frame on the empty slide that holds "{a}" and "{b}" wholly and "{c}" only in part'))
def _draw_frame(world, a, b, c):
    ann = world.ann
    boxes = [shape_of(ann, name).bounding_box() for name in (a, b)]
    assert all(boxes)
    left, top = min(x["x"] for x in boxes) - 8, min(x["y"] for x in boxes) - 8  # type: ignore[index]
    right = max(x["x"] + x["width"] for x in boxes) + 8  # type: ignore[index]
    bottom = max(x["y"] + x["height"] for x in boxes) + 8  # type: ignore[index]
    part = shape_of(ann, c).bounding_box()
    assert part and part["x"] < left < part["x"] + part["width"], "the frame takes only a part of the third"
    # from the bottom right, which only the empty slide is under, to the top left
    ann.page.mouse.move(right, bottom)
    ann.page.mouse.down()
    ann.page.mouse.move(left, top, steps=8)
    ann.page.mouse.up()


@then(parsers.parse('"{a}" and "{b}" are selected, and "{c}" is not'))
def _selected_not(world, a, b, c):
    eventually(lambda: equal(sorted(selected(world.ann)), sorted([a, b])))
    assert c not in selected(world.ann)


@when("I choose Edit ▸ Select all objects")
def _select_all(world):
    ann = world.ann
    ann.page.keyboard.press("Escape")
    ann.page.click('.menus .title:text-is("Edit")')
    ann.page.locator(".menus .drop [role=menuitem]", has_text=re.compile("^Select all objects", re.I)).first.click()


@then(parsers.parse('"{a}", "{b}" and "{c}" are selected'))
def _three_selected(world, a, b, c):
    eventually(lambda: equal(sorted(selected(world.ann)), sorted([a, b, c])))


@when(parsers.parse('Ben, an editor, presses "{name}"'))
def _ben_presses(world, scene, name):
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["shapes"].press_on(ben, name)
    scene["pressed"] = name


@then("Ben is told that I hold it, and he cannot move it")
def _ben_is_told(world, scene):
    ben, name = world.people["Ben"], scene["pressed"]
    eventually(lambda: equal(" ".join(notices(ben)), "ann", within=True))
    assert name not in selected(ben)
    before = _left(world.ann, name)
    box = shape_of(ben, name).bounding_box()
    assert box
    across, down = scene["shapes"].corner[name]
    x = box["x"] + (6 if across == "left" else box["width"] - 6)
    y = box["y"] + (6 if down == "top" else box["height"] - 6)
    ben.page.mouse.move(x, y)
    ben.page.mouse.down()
    ben.page.mouse.move(x + 100 * _scale(ben), y, steps=8)
    ben.page.mouse.up()
    ben.page.wait_for_timeout(500)  # a move that went through has come back by now
    assert abs(_left(world.ann, name) - before) < 1, "it did not move"
