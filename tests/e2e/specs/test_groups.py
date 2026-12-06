"""Several objects at once, and groups of objects: the steps of ``claudiaoffice-log/specs/creates/groups.feature``
(E10.34, D1745 to D1751).

The three shapes come from a presentation file, as `slide_objects.py` makes them: "Head" in front, "Arm" behind it and
"Body" at the back. Where an object is, is read from the page, in slide units (the slide is 1600 units wide).
"""

from __future__ import annotations

import math
import re

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import Shapes, equal, front_first, history, notices, selected, shape_of
from things import insert_picture, insert_text_box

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


def _corner(person: Person, name: str) -> tuple[float, float]:
    """Where the top-left corner of ``name`` is, in slide units from the slide's own."""
    box, slide = shape_of(person, name).bounding_box(), person.page.locator(SLIDE).bounding_box()
    assert box and slide
    return (box["x"] - slide["x"]) / _scale(person), (box["y"] - slide["y"]) / _scale(person)


def _left(person: Person, name: str) -> float:
    return _corner(person, name)[0]


def _remember(person: Person, scene: dict) -> None:
    scene["entries"] = len(history(person))
    scene["corner"] = {name: _corner(person, name) for name in scene["shapes"].names}
    scene.setdefault("first corner", dict(scene["corner"]))


def _member_for(scene: dict, name: str) -> str:
    """A shape to press for ``name``: the shape itself, or for a group its first member."""
    return scene.get("groups", {}).get(name, [name])[0]


def _group_of(person: Person, name: str) -> str | None:
    """The id of the outermost group a shape is drawn in, or ``None``."""
    return shape_of(person, name).get_attribute("data-group")


def _name_of_selected(person: Person) -> str:
    """The name Name & describe… shows for what is selected; the dialog is closed again, and gone before the next
    press, which would otherwise land on it."""
    person.page.keyboard.press("Control+Alt+d")
    person.page.wait_for_selector(".modal input[type=text]")
    name = person.page.input_value(".modal input[type=text]")
    person.page.keyboard.press("Escape")
    person.page.wait_for_selector(".modal", state="detached")
    return name


def _choose_format(person: Person, entry: str) -> None:
    person.page.click('.menus .title:text-is("Format")')
    person.page.locator(
        ".menus .drop [role=menuitem]", has_text=re.compile(f"^{re.escape(entry)}(?![a-z])")
    ).first.click()


def _make_group(person: Person, scene: dict, members: list[str], name: str) -> None:
    """Select ``members`` and choose Format ▸ Group; ``name`` is what the group is expected to be called."""
    first = members[0]
    if first in scene.get("groups", {}):
        scene["shapes"].select_group(person, _member_for(scene, first))
    else:
        scene["shapes"].select(person, first)
    for member in members[1:]:
        scene["shapes"].press_on(person, _member_for(scene, member), shift=True)
    _remember(person, scene)
    _choose_format(person, "Group")
    inside = [shape for member in members for shape in scene.get("groups", {}).get(member, [member])]
    eventually(lambda: equal(len({_group_of(person, shape) for shape in inside} - {None}), 1))
    scene.setdefault("groups", {})[name] = inside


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


STEP = {"to the right": (1, 0), "down": (0, 1)}


@when(parsers.parse('I drag "{name}" {units:d} units {direction}'))
def _drag(world, scene, name, units, direction):
    ann = world.ann
    _remember(ann, scene)
    x, y = scene["shapes"].own_spot(ann, _member_for(scene, name))
    dx, dy = STEP[direction]
    ann.page.mouse.move(x, y)
    ann.page.mouse.down()
    ann.page.mouse.move(x + dx * units * _scale(ann), y + dy * units * _scale(ann), steps=8)
    ann.page.mouse.up()


MOVED_AS_ONE = '"{first}" and "{second}" have both moved {units:d} units {direction}, as one entry in the history'


@then(parsers.parse(MOVED_AS_ONE))
def _moved_as_one(world, scene, first, second, units, direction):
    ann = world.ann
    dx, dy = STEP[direction]

    def moved() -> None:
        for name in (first, second):
            x, y = _corner(ann, name)
            was_x, was_y = scene["corner"][name]
            assert abs(x - was_x - dx * units) < 2 and abs(y - was_y - dy * units) < 2, (name, (x, y), (was_x, was_y))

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
    x, y = scene["shapes"].own_spot(ben, name)
    ben.page.mouse.move(x, y)
    ben.page.mouse.down()
    ben.page.mouse.move(x + 100 * _scale(ben), y, steps=8)
    ben.page.mouse.up()
    ben.page.wait_for_timeout(500)  # a move that went through has come back by now
    assert abs(_left(world.ann, name) - before) < 1, "it did not move"


# ------------------------------------------------------------------------------------------ group and ungroup
@when("I choose Format ▸ Group")
def _group(world, scene):
    ann = world.ann
    chosen = selected(ann)
    _remember(ann, scene)
    _choose_format(ann, "Group")
    eventually(lambda: equal(len({_group_of(ann, shape) for shape in chosen} - {None}), 1))
    scene.setdefault("groups", {})["Group 1"] = chosen


@then(parsers.parse('one object "{name}" is selected, its frame around "{a}" and "{b}"'))
def _group_selected(world, name, a, b):
    ann = world.ann
    frame = ann.page.locator("[data-testid=selected-frame]")
    eventually(lambda: equal(frame.count(), 1))
    assert frame.get_attribute("data-id") == _group_of(ann, a) == _group_of(ann, b)
    around = frame.bounding_box()
    for member in (a, b):
        box = shape_of(ann, member).bounding_box()
        assert around and box
        assert around["x"] - 1 <= box["x"] and box["x"] + box["width"] <= around["x"] + around["width"] + 1, member
    assert _name_of_selected(ann) == name


@then("the history has one entry for it")
def _one_entry(world, scene):
    eventually(lambda: equal(len(history(world.ann)) - scene["entries"], 1))


@when("I reload the page")
def _reload(world):
    world.ann.reopen()


@then(parsers.parse('"{name}" is still there, with "{a}" and "{b}" in it'))
@then(parsers.parse('"{name}" is back, with "{a}" and "{b}" in it'))
def _still_a_group(world, scene, name, a, b):
    ann = world.ann
    eventually(lambda: equal(_group_of(ann, a) is not None and _group_of(ann, a) == _group_of(ann, b), True))
    scene["shapes"].select_group(ann, a)
    assert _name_of_selected(ann) == name


@then(parsers.parse('"{name}" lies in front of "{other}"'))
def _group_in_front(world, scene, name, other):
    order = front_first(world.ann)
    assert all(order.index(member) < order.index(other) for member in scene["groups"][name]), order


@then(parsers.parse('inside "{name}" "{a}" lies in front of "{b}"'))
def _inside_order(world, name, a, b):
    order = front_first(world.ann)
    assert order.index(a) < order.index(b) and _group_of(world.ann, a) == _group_of(world.ann, b), order


@given(parsers.parse('"{a}" and "{b}" are a group "{name}"'))
def _a_group(world, scene, a, b, name):
    _make_group(world.ann, scene, [a, b], name)
    _remember(world.ann, scene)


@when(parsers.parse('I select "{name}" and choose Format ▸ Ungroup'))
def _ungroup(world, scene, name):
    ann = world.ann
    scene["shapes"].select_group(ann, scene["groups"][name][0])
    _remember(ann, scene)
    _choose_format(ann, "Ungroup")


THEY_ARE_BACK = (
    '"{a}" and "{b}" are on the slide with their names, at their places and in their order, and "{name}" is gone'
)


@then(parsers.parse(THEY_ARE_BACK))
def _ungrouped(world, scene, a, b, name):  # noqa: ARG001 (the group is gone when no shape is drawn in one)
    ann = world.ann
    eventually(lambda: equal([_group_of(ann, a), _group_of(ann, b)], [None, None]))
    for member in (a, b):
        x, y = _corner(ann, member)
        was_x, was_y = scene["first corner"][member]
        assert abs(x - was_x) < 2 and abs(y - was_y) < 2, member
    order = front_first(ann)
    assert order.index(a) < order.index(b), order
    scene["shapes"].select(ann, a)
    assert _name_of_selected(ann) == a


@when(parsers.parse("I open Format"))
def _open_format(world):
    world.ann.page.click('.menus .title:text-is("Format")')


@then(parsers.parse("{entry} is not there"))
def _not_there(world, entry):
    entries = world.ann.page.eval_on_selector_all(
        ".menus .drop [role=menuitem]", "els => els.map(e => e.textContent.trim())"
    )
    assert not any(re.match(f"^{re.escape(entry)}(?![a-z])", e) for e in entries), entries


@when(parsers.parse('I select "{group}" and "{other}" and choose Format ▸ Group'))
def _group_again(world, scene, group, other):
    _make_group(world.ann, scene, [group, other], "Group 2")


@then(parsers.re(r'"(?P<outer>[^"]+)" holds "(?P<inner>[^"]+)" and "(?P<other>[^"]+)"$'))
def _holds(world, scene, outer, inner, other):
    ann = world.ann
    shapes = scene["groups"][inner] + [other]
    eventually(lambda: equal(len({_group_of(ann, shape) for shape in shapes}), 1))
    scene["shapes"].select_group(ann, other)
    assert _name_of_selected(ann) == outer


@when(parsers.parse('I ungroup "{name}"'))
def _ungroup_named(world, scene, name):
    _ungroup(world, scene, name)


@then(parsers.parse('"{inner}" and "{other}" are on the slide, and "{again}" still holds "{a}" and "{b}"'))
def _inner_kept(world, scene, inner, other, again, a, b):  # noqa: ARG001
    ann = world.ann
    eventually(lambda: equal(_group_of(ann, other), None))
    assert _group_of(ann, a) is not None and _group_of(ann, a) == _group_of(ann, b)
    scene["shapes"].select_group(ann, a)
    assert _name_of_selected(ann) == inner


@when(parsers.parse('I select "{name}" and press Delete'))
def _delete_group(world, scene, name):
    scene["shapes"].select_group(world.ann, scene["groups"][name][0])
    world.ann.page.keyboard.press("Delete")


@then(parsers.parse('only "{name}" is left on the slide'))
def _only(world, name):
    eventually(lambda: equal(front_first(world.ann), [name]))


@given(parsers.parse('Ann made me a viewer of "{document}"'))
def _made_a_viewer(world, scene, document):  # noqa: ARG001
    ben = world.join("Ben")
    world.ann.share(ben, "viewer")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["me"] = ben


@when(parsers.parse('I select "{a}" and "{b}" and press the key of Group'))
def _viewer_groups(world, scene, a, b):
    me = scene.get("me") or world.ann
    _choose_both(me, scene, a, b)
    me.page.keyboard.press("Control+Alt+Shift+2")


@then(parsers.parse('a notice says "{words}"'))
def _notice(world, scene, words):
    me = scene.get("me") or world.ann
    eventually(lambda: equal(notices(me), words, within=True))


@given(parsers.parse('"{a}" and "{b}" are a group "{name}", and Ben, an editor, has selected it'))
def _held_by_ben(world, scene, a, b, name):
    _make_group(world.ann, scene, [a, b], name)
    scene["shapes"].let_go(world.ann)
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["shapes"].select_group(ben, a)


@when(parsers.parse('I press "{name}"'))
def _ann_presses(world, scene, name):
    scene["shapes"].press_on(world.ann, name)
    scene["pressed"] = name


@then(parsers.parse('I am told that Ben holds "{name}", and "{member}" is not selected'))
def _told_ben_holds(world, member, name):  # noqa: ARG001
    ann = world.ann
    eventually(lambda: equal(" ".join(notices(ann)).lower(), "ben", within=True))
    assert ann.page.locator("[data-testid=selected-frame]").count() == 0, "nothing is selected"


@then("Format offers me neither Ungroup nor Arrange for it")
def _nothing_offered(world):
    ann = world.ann
    ann.page.click('.menus .title:text-is("Format")')
    entries = ann.page.eval_on_selector_all(".menus .drop [role=menuitem]", "els => els.map(e => e.textContent.trim())")
    assert not any(e.startswith(("Ungroup", "Arrange")) for e in entries), entries


# ------------------------------------------------------------------------------------------------------- turning
ROTATE_BY = "Control+Alt+Shift+z"
FIELD = "form.rotate input[type=text]"


def _turn_selected(person: Person, degrees: int) -> None:
    """Rotate By… on what is selected: the angle typed, and Enter."""
    person.page.keyboard.press(ROTATE_BY)
    person.page.locator(FIELD).fill(str(degrees))
    person.page.locator(FIELD).press("Enter")


def _angle(person: Person, name: str) -> int:
    """The angle ``name`` is drawn at, whole degrees."""
    style = shape_of(person, name).get_attribute("style") or ""
    found = re.search(r"rotate\((-?\d+)deg\)", style)
    return int(found.group(1)) if found else 0


def _centre(person: Person, name: str) -> tuple[float, float]:
    """The centre of ``name`` in slide units (a turned box turns about its centre, so its bounding box keeps it)."""
    box, slide = shape_of(person, name).bounding_box(), person.page.locator(SLIDE).bounding_box()
    assert box and slide
    scale = _scale(person)
    return (box["x"] + box["width"] / 2 - slide["x"]) / scale, (box["y"] + box["height"] / 2 - slide["y"]) / scale


GROUP_AND_TURN = '"{a}" and "{b}" are a group "{name}", and "{turned}" is turned by {degrees:d}°'


@given(parsers.parse(GROUP_AND_TURN))
def _a_group_with_a_turn(world, scene, a, b, name, turned, degrees):
    ann = world.ann
    scene["shapes"].select(ann, turned)
    _turn_selected(ann, degrees)
    eventually(lambda: equal(_angle(ann, turned), degrees))
    _make_group(ann, scene, [a, b], name)
    scene["centres"] = {shape: _centre(ann, shape) for shape in (a, b)}
    scene["angles"] = {shape: _angle(ann, shape) for shape in (a, b)}
    scene["pivot"] = _frame_centre(ann)


def _frame_centre(person: Person) -> tuple[float, float]:
    """The centre of the selected object's frame, in slide units (a turned frame keeps it)."""
    frame = person.page.locator("[data-testid=selected-frame]").bounding_box()
    slide = person.page.locator(SLIDE).bounding_box()
    assert frame and slide
    scale = _scale(person)
    return (frame["x"] + frame["width"] / 2 - slide["x"]) / scale, (
        frame["y"] + frame["height"] / 2 - slide["y"]
    ) / scale


@when(parsers.parse('I turn "{name}" to {degrees:d}°'))
@when(parsers.parse('I turn "{name}" back to {degrees:d}°'))
def _turn_group(world, scene, name, degrees):
    ann = world.ann
    scene["shapes"].select_group(ann, scene["groups"][name][0])
    _turn_selected(ann, degrees)
    scene["turn"] = degrees


TURNED_ABOUT = (
    '"{a}" and "{b}" turn about the centre of "{name}", and "{turned}" still lies at {degrees:d}° to the group'
)


@then(parsers.parse(TURNED_ABOUT))
def _turned_about(world, scene, a, b, name, turned, degrees):  # noqa: ARG001
    ann, turn = world.ann, scene["turn"]
    eventually(lambda: equal(_angle(ann, turned), (degrees + turn) % 360))
    px, py = scene["pivot"]
    # the group may have been moved to keep its turned outline on the slide (D1022): it turned about its centre there
    qx, qy = _frame_centre(ann)
    for shape in (a, b):
        x, y = scene["centres"][shape]
        r = math.radians(turn)
        want = (
            qx + (x - px) * math.cos(r) - (y - py) * math.sin(r),
            qy + (x - px) * math.sin(r) + (y - py) * math.cos(r),
        )
        got = _centre(ann, shape)
        assert abs(got[0] - want[0]) < 2 and abs(got[1] - want[1]) < 2, (shape, got, want)


@then(parsers.parse('Rotate by… shows {degrees:d}° for "{name}"'))
def _rotate_by_shows(world, degrees, name):  # noqa: ARG001
    ann = world.ann
    ann.page.keyboard.press(ROTATE_BY)
    assert ann.page.locator(FIELD).input_value().strip().rstrip("°") == str(degrees)
    ann.page.keyboard.press("Escape")


@then(parsers.parse('"{a}" and "{b}" lie exactly where they lay before, "{turned}" at {degrees:d}°'))
def _exactly_back(world, scene, a, b, turned, degrees):
    ann = world.ann
    eventually(lambda: equal(_angle(ann, turned), degrees))
    for shape in (a, b):
        got, was = _centre(ann, shape), scene["centres"][shape]
        assert abs(got[0] - was[0]) < 1 and abs(got[1] - was[1]) < 1, (shape, got, was)
    assert {shape: _angle(ann, shape) for shape in (a, b)} == scene["angles"]


@then(parsers.parse('only "{name}" is selected, and a notice says that "{group}" is held by Ben'))
def _only_selected(world, name, group):
    ann = world.ann
    eventually(lambda: equal(selected(ann), [name]))
    said = " ".join(notices(ann))
    assert group in said and "ben" in said.lower(), said


# --------------------------------------------------------------------------------------------- inside a group
@then(parsers.parse('"{name}" is selected'))
def _group_is_selected(world, scene, name):
    ann = world.ann
    group = _group_of(ann, scene["groups"][name][0])
    frame = ann.page.locator("[data-testid=selected-frame]")
    eventually(lambda: equal(frame.first.get_attribute("data-id") if frame.count() else None, group))


@when("I press Enter")
def _enter(world):
    world.ann.page.keyboard.press("Enter")


INSIDE = '"{member}" is selected inside "{name}", the rest of the slide is veiled, and the bar says "{way}"'


@then(parsers.parse(INSIDE))
def _inside(world, scene, member, name, way):  # noqa: ARG001
    ann = world.ann
    eventually(lambda: equal(selected(ann), [member]))
    others = [shape for shape in scene["shapes"].names if shape not in scene["groups"][name]]
    for other in others:
        assert "veiled" in (shape_of(ann, other).get_attribute("class") or ""), other
    assert ann.page.locator("[data-testid=way]").inner_text().strip() == way


@when("I press Esc")
def _esc(world):
    world.ann.page.keyboard.press("Escape")


@then(parsers.parse('"{name}" is selected again, and the veil is gone'))
def _out_again(world, scene, name):
    _group_is_selected(world, scene, name)
    ann = world.ann
    for shape in scene["shapes"].names:
        assert "veiled" not in (shape_of(ann, shape).get_attribute("class") or ""), shape
    assert ann.page.locator("[data-testid=way]").inner_text().strip() == ""


# ----------------------------------------------------------------------------------------- cut, copy and paste
def _drawn(person: Person) -> list[tuple[str, str | None]]:
    """The words of what is drawn on the slide and the group each is drawn in, front first, as the page lists them."""
    painted = person.page.eval_on_selector_all(
        "[data-testid=slide] .obj",
        "els => els.map(e => [e.querySelector('.words')?.textContent.trim() ?? '', e.getAttribute('data-group')])",
    )
    return [(words, group) for words, group in painted]


@when(parsers.parse('I select "{name}", copy it and paste it'))
def _copy_paste(world, scene, name):
    ann = world.ann
    scene["shapes"].select_group(ann, scene["groups"][name][0])
    scene["copied"] = _group_of(ann, scene["groups"][name][0])
    _remember(ann, scene)
    ann.page.keyboard.press("Control+c")
    ann.page.keyboard.press("Control+v")


PASTED = (
    "a second group lies on the slide in front of everything, one step of the grid lower and to the right, with two "
    'members that look like "{a}" and "{b}"'
)


@then(parsers.parse(PASTED))
def _pasted_group(world, scene, a, b):
    ann = world.ann

    def two_in_front() -> None:
        (first, g1), (second, g2) = _drawn(ann)[:2]
        assert g1 == g2 and g1 not in (None, scene["copied"]), _drawn(ann)
        assert {first, second} == {a, b}, _drawn(ann)

    eventually(two_in_front)
    scene["pasted"] = _drawn(ann)[0][1]
    for words in (a, b):
        original, copy = (_box_in(ann, words, group) for group in (scene["copied"], scene["pasted"]))
        dx, dy = copy["x"] - original["x"], copy["y"] - original["y"]
        assert dx > 0 and abs(dx - dy) < 1, (words, dx, dy)  # one step right and down, the same both ways


def _member(person: Person, words: str, group: str):
    """The drawn object with ``words`` in the group ``group`` (a copy and its original have the same words)."""
    return person.page.locator(f'[data-testid=slide] .obj[data-group="{group}"]').filter(
        has_text=re.compile(f"^{re.escape(words)}$")
    )


def _box_in(person: Person, words: str, group: str) -> dict:
    box = _member(person, words, group).bounding_box()
    assert box, (words, group)
    return box


def _press_pasted(person: Person, scene: dict, words: str, *, double: bool = False) -> None:
    """Press the pasted copy of ``words`` where nothing of its group covers it; the copy lies in front of all."""
    x, y = scene["shapes"].own_spot(person, words, _member(person, words, scene["pasted"]))
    if double:
        person.page.mouse.dblclick(x, y)
    else:
        person.page.mouse.click(x, y)


@then(parsers.parse('they are called "{group}", "{first}" and "{second}", the first free names of their kinds'))
def _pasted_names(world, scene, group, first, second):
    ann = world.ann
    frame = ann.page.locator("[data-testid=selected-frame]")
    eventually(lambda: equal(frame.first.get_attribute("data-id") if frame.count() else None, scene["pasted"]))
    assert _name_of_selected(ann) == group
    names = set()
    for words, _ in [d for d in _drawn(ann) if d[1] == scene["pasted"]]:
        # Esc that closes the dialog closes only the dialog (UX-112): once inside the group a press selects a member,
        # and a double press there would begin writing in it
        way = ann.page.locator("[data-testid=way]")
        inside = way.count() > 0 and way.inner_text().strip().endswith(group)
        _press_pasted(ann, scene, words, double=not inside)
        eventually(lambda: equal(ann.page.locator("[data-testid=way]").inner_text().strip().endswith(group), True))
        names.add(_name_of_selected(ann))
    assert names == {first, second}, names


@then("the history has one entry for the paste")
def _one_paste_entry(world, scene):
    eventually(lambda: equal(len(history(world.ann)) - scene["entries"], 1))


@given(parsers.parse("a {kind} is selected"))
def _a_kind_selected(world, scene, kind):
    ann = world.ann
    if kind == "shape":
        scene["shapes"].select(ann, "Head")
    elif kind == "group":
        _make_group(ann, scene, ["Head", "Body"], "Group 1")
    elif kind == "text box":
        insert_text_box(ann)
    elif kind == "picture":
        insert_picture(ann)
    frame = ann.page.locator("[data-testid=selected-frame]")
    eventually(lambda: equal(frame.count(), 1))


@when("I open its menu")
def _open_its_menu(world):
    ann = world.ann
    selected = ann.page.locator("[data-testid=selected-frame]")
    frame, chosen = selected.bounding_box(), selected.get_attribute("data-id")
    assert frame
    # a right press in the middle of the selected frame; where more objects lie there, that opens the list of them
    # (D1742), and a right press on its row opens its menu
    ann.page.mouse.click(frame["x"] + frame["width"] / 2, frame["y"] + frame["height"] / 2, button="right")
    row = ann.page.locator(f"[data-testid=objects-list] [data-testid='row-{chosen}']")
    menu = ann.page.locator("[role=menu]:not(.menus [role=menu])")
    eventually(lambda: equal(menu.count() + row.count() > 0, True))
    if not menu.count():
        row.click(button="right")


@then("it offers Cut and Copy")
def _offers_cut_copy(world):
    menu = world.ann.page.locator("[role=menu]:not(.menus [role=menu])")
    menu.wait_for()
    entries = menu.locator("[role=menuitem]").all_inner_texts()
    for entry in ("Cut", "Copy"):
        assert any(e.strip().startswith(entry) for e in entries), entries


# ------------------------------------------------------------------------------------ groups made in the objects list
LIST = "[data-testid=objects-list]"
ROWS = f"{LIST} [role=treeitem]"


def _overlap(person: Person, scene: dict) -> tuple[float, float]:
    """The middle of the spot where the three shapes overlap, in the window."""
    boxes = [shape_of(person, name).bounding_box() for name in scene["shapes"].names]
    assert all(boxes)
    left, right = max(b["x"] for b in boxes), min(b["x"] + b["width"] for b in boxes)
    top, bottom = max(b["y"] for b in boxes), min(b["y"] + b["height"] for b in boxes)
    return (left + right) / 2, (top + bottom) / 2


def _open_list(person: Person, scene: dict) -> None:
    """The list "Objects here" where the shapes overlap: a right press there, or, where one object lies there (a group
    of all three), Format ▸ Arrange ▸ Objects here… for it."""
    if person.page.locator(LIST).count():
        return
    person.page.mouse.click(*_overlap(person, scene), button="right")
    menu = person.page.locator("[role=menu]:not(.menus [role=menu])")
    eventually(lambda: equal(person.page.locator(LIST).count() + menu.count() > 0, True))
    if menu.count():
        person.page.keyboard.press("Escape")
        scene["shapes"].select_group(person, scene["shapes"].names[0])
        person.page.keyboard.press("Control+Alt+Shift+4")
    person.page.locator(LIST).wait_for()


def _row(person: Person, name: str):
    return person.page.locator(ROWS).filter(
        has=person.page.locator(".name", has_text=re.compile(f"^{re.escape(name)}$"))
    )


def _open_groups(person: Person) -> None:
    """Every group row of the list opened, so that its members show."""
    shut = person.page.locator(f"{ROWS}[aria-expanded=false] .twist")
    for _ in range(10):
        if not shut.count():
            return
        shut.first.click()


def _tree(person: Person, scene: dict) -> list[tuple[int, str]]:
    """The rows of the whole slide with every group open, as (level, name), front first."""
    was_open = person.page.locator(LIST).count() > 0
    _open_list(person, scene)
    switch = person.page.locator(f"{LIST} input[role=switch]")
    if not switch.is_checked():
        switch.click()
    _open_groups(person)
    rows = person.page.locator(ROWS).evaluate_all(
        "els => els.map(e => [Number(e.getAttribute('aria-level')), e.querySelector('.name').textContent.trim()])"
    )
    if not was_open:
        person.page.keyboard.press("Escape")
    return [tuple(r) for r in rows]


def _members(tree: list[tuple[int, str]], group: str) -> list[str]:
    """The names of the rows right inside ``group``, front first."""
    at = next(i for i, (_, name) in enumerate(tree) if name == group)
    level, out = tree[at][0], []
    for depth, name in tree[at + 1 :]:
        if depth <= level:
            break
        if depth == level + 1:
            out.append(name)
    return out


def _drag_row(person: Person, row: str, target: str, *, rest: bool, edge: str = "middle", let_go: bool = True) -> None:
    """Press the row ``row`` and move to the middle of ``target`` (or just above it), in steps; rest there long enough
    for a group to form, or not."""
    start = _row(person, row).bounding_box()
    end = _row(person, target).bounding_box()
    assert start and end
    grip = start["x"] + 12  # by its grip: a press on the name opens the name's field (D1752)
    person.page.mouse.move(grip, start["y"] + start["height"] / 2)
    person.page.mouse.down()
    y = end["y"] + (end["height"] / 2 if edge == "middle" else 2)
    for step in range(1, 9):
        sy = start["y"] + start["height"] / 2
        person.page.mouse.move(grip, sy + (y - sy) * step / 8)
    if rest:
        person.page.wait_for_timeout(700)
    if let_go:
        person.page.mouse.up()


@given('the list "Objects here" is open where the three shapes overlap')
def _list_open(world, scene):
    _remember(world.ann, scene)
    _open_list(world.ann, scene)


@given(parsers.parse('the list "Objects here" is open where the three shapes overlap, with "{name}" focused'))
def _list_open_focused(world, scene, name):
    _list_open(world, scene)
    _row(world.ann, name).focus()


@when(parsers.parse('I drag the row "{row}" onto the middle of the row "{target}" and rest there'))
def _rest_on(world, scene, row, target):
    _drag_row(world.ann, row, target, rest=True, let_go=False)


@then(
    parsers.parse('the list shows "{a}" and "{b}" framed together as a new row "{name}", and the slide outlines both')
)
def _forming(world, scene, a, b, name):
    page = world.ann.page
    eventually(lambda: equal(page.locator("[data-testid=forming-row]").inner_text().strip(), name))
    assert page.locator(f"{ROWS}.forming .name").inner_text().strip() == a
    assert page.locator("[data-testid=docked-row]").inner_text().strip() == b
    assert page.locator("[data-testid=listed-outline]").count() == 2
    assert page.locator("[data-testid=forming-box]").count() == 1


@when("I let go")
def _let_go_row(world):
    world.ann.page.mouse.up()


@then(parsers.parse('"{name}" holds "{a}" and "{b}", and lies in front of "{other}"'))
def _made_in_front(world, scene, name, a, b, other):
    ann = world.ann
    eventually(lambda: equal(_group_of(ann, a) is not None and _group_of(ann, a) == _group_of(ann, b), True))
    tree = _tree(ann, scene)
    assert sorted(_members(tree, name)) == sorted([a, b]), tree
    top = [n for level, n in tree if level == 1]
    assert top.index(name) < top.index(other), tree


@then(parsers.parse('a notice says "{text}" and offers Undo'))
def _notice_with_undo(world, text):
    toast = world.ann.page.locator(".toast")
    eventually(lambda: equal(text in toast.inner_text(), True))
    assert toast.get_by_role("button", name="Undo").count() == 1


@when(parsers.parse('I drag the row "{row}" up past "{a}" and "{b}" without resting and let go above "{target}"'))
def _pass_over(world, scene, row, a, b, target):  # noqa: ARG001 (the rows passed lie between)
    _remember(world.ann, scene)
    _drag_row(world.ann, row, target, rest=False, edge="top")


@then(parsers.parse('"{name}" lies in front of the others, and no group was made'))
def _in_front_no_group(world, scene, name):
    ann = world.ann
    eventually(lambda: equal(front_first(ann)[0], name))
    assert all(_group_of(ann, shape) is None for shape in scene["shapes"].names)


@when(parsers.parse('I drop the row "{row}" on the row "{target}" in the list "Objects here"'))
@when(parsers.parse('I drop the row "{row}" on the row "{target}"'))
def _drop_on(world, scene, row, target):
    _remember(world.ann, scene)
    _open_list(world.ann, scene)
    _open_groups(world.ann)
    _drag_row(world.ann, row, target, rest=True)


@then(parsers.parse('"{group}" holds "{a}", "{b}" and "{c}", "{last}" as the last member'))
def _holds_three(world, scene, group, a, b, c, last):
    ann = world.ann
    eventually(lambda: equal(len({_group_of(ann, s) for s in (a, b, c)} - {None}), 1))
    members = _members(_tree(ann, scene), group)
    assert sorted(members) == sorted([a, b, c]) and members[-1] == last, members


@then(parsers.parse('the notice offers "{offer}"'))
def _notice_offers(world, offer):
    eventually(lambda: equal(world.ann.page.locator(".toast").get_by_role("button", name=offer).count(), 1))


@when(parsers.parse('I choose "{offer}"'))
def _choose_offer(world, offer):
    world.ann.page.locator(".toast").get_by_role("button", name=offer).click()


@then(parsers.parse('"{outer}" holds "{a}" and "{b}", and "{inner}" holds "{c}" and "{d}"'))
def _nested(world, scene, outer, a, b, inner, c, d):
    ann = world.ann

    def as_said() -> None:
        tree = _tree(ann, scene)
        assert sorted(_members(tree, outer)) == sorted([a, b]), tree
        assert sorted(_members(tree, inner)) == sorted([c, d]), tree

    eventually(as_said)


@given(parsers.parse('"{a}" and "{b}" are a group "{name}", open in the list "Objects here"'))
def _group_open(world, scene, a, b, name):
    _make_group(world.ann, scene, [a, b], name)
    _open_list(world.ann, scene)
    _open_groups(world.ann)


@given(parsers.parse('"{a}", "{b}" and "{c}" are a group "{name}", open in the list "Objects here"'))
def _three_group_open(world, scene, a, b, c, name):
    _make_group(world.ann, scene, [a, b, c], name)
    _open_list(world.ann, scene)
    _open_groups(world.ann)


def _take_out(person: Person, row: str) -> None:
    box = _row(person, row).bounding_box()
    assert box
    x, y = box["x"] + 28, box["y"] + box["height"] / 2  # the grip of a member's row, one level in
    person.page.mouse.move(x, y)
    person.page.mouse.down()
    for step in range(1, 9):  # to the left and a little down, below the group's rows
        person.page.mouse.move(x - 50 * step / 8, y + 6 * step / 8)
    person.page.mouse.up()


@when(parsers.parse('I drag the row "{row}" to the left, below "{group}", and let go'))
def _drag_left(world, scene, row, group):  # noqa: ARG001
    _take_out(world.ann, row)


@when(parsers.parse('I drag the row "{row}" out in the same way'))
def _drag_out_again(world, scene, row):
    _open_groups(world.ann)
    _take_out(world.ann, row)


@then(parsers.parse('"{name}" lies on the slide behind "{group}", and "{group2}" holds "{a}" and "{b}"'))
def _taken_out(world, scene, name, group, group2, a, b):  # noqa: ARG001 (the same group)
    ann = world.ann
    eventually(lambda: equal(_group_of(ann, name), None))
    tree = _tree(ann, scene)
    top = [n for level, n in tree if level == 1]
    assert top.index(group) + 1 == top.index(name), tree
    assert sorted(_members(tree, group)) == sorted([a, b]), tree


@then(parsers.parse('"{group}" is gone, and a notice says "{text}"'))
def _gone(world, scene, group, text):
    ann = world.ann
    eventually(lambda: equal(all(_group_of(ann, s) is None for s in scene["shapes"].names), True))
    assert text in ann.page.locator(".toast").inner_text()
    assert group not in [n for _, n in _tree(ann, scene)]


@given(parsers.parse('Ben, an editor, has selected "{name}"'))
def _ben_has_selected(world, scene, name):
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["shapes"].select(ben, name)


@when(parsers.parse('I drag the row "{row}" onto the middle of the row "{target}" in the list "Objects here"'))
def _rest_on_held(world, scene, row, target):
    _remember(world.ann, scene)
    _open_list(world.ann, scene)
    eventually(lambda: equal(_row(world.ann, target).locator(".holder").count(), 1))
    _drag_row(world.ann, row, target, rest=True, let_go=False)


@then(parsers.parse('the list shows only a line, and letting go moves "{name}" without making a group'))
def _only_a_line(world, scene, name):
    page = world.ann.page
    assert not page.locator("[data-testid=forming-row]").count()
    assert page.locator(f"{ROWS}.line, {ROWS}.line-below").count() == 1
    page.mouse.up()
    eventually(lambda: equal(len(history(world.ann)) - scene["entries"], 1))
    assert _group_of(world.ann, name) is None


@when("I press Shift+↓ and then the key of Group")
def _shift_down_group(world):
    page = world.ann.page
    page.keyboard.press("Shift+ArrowDown")
    page.keyboard.press("Control+Alt+Shift+2")


@then(parsers.parse('"{name}" holds "{a}" and "{b}", and I hear "{words}"'))
def _made_and_said(world, scene, name, a, b, words):
    ann = world.ann
    eventually(lambda: equal(_group_of(ann, a) is not None and _group_of(ann, a) == _group_of(ann, b), True))
    eventually(lambda: equal(words in ann.page.locator(f"{LIST} [role=status]").inner_text(), True))
    assert sorted(_members(_tree(ann, scene), name)) == sorted([a, b])
