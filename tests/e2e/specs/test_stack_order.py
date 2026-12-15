"""The order objects lie in on a slide: the steps of ``claudiaoffice-log/specs/creates/stack-order.feature`` (E10.33,
D1740, D1741).

The three shapes come from a presentation file, as `slide_objects.py` makes them. What lies in front is read from what
a person sees: the page lists the objects front first, as a screen reader reads them (UX-116), paints each at its place
in the stack, and at the spot where all three overlap shows the one in front.
"""

from __future__ import annotations

import re

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import Shapes, equal, front_first, history, notices, seen_on_top, selected, shape_of
from things import OBJECTS, PICTURE, insert_picture

scenarios("../../../claudiaoffice-log/specs/creates/stack-order.feature")

CONTEXT_MENU = "[role=menu]:not(.menus [role=menu])"
BRING_TO_FRONT = "Control+Shift+ArrowUp"  # D2141


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def scene() -> dict:
    """What a scenario remembers between steps: who "I" am, the shapes, and how long the history was."""
    return {}


def me(world: World, scene: dict) -> Person:
    return scene.get("me") or world.ann


def _lies_over(person: Person, front: str, *others: str) -> None:
    order = front_first(person)
    assert all(order.index(front) < order.index(other) for other in others), order
    if order[0] == front:  # in front of everything: it is what the spot shows
        assert seen_on_top(person) == front, seen_on_top(person)


def _remember_history(person: Person, scene: dict) -> None:
    scene["entries"] = len(history(person))


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    world.join("Ann", "creates")


THREE = 'on its slide "{slide}" the shapes "{a}", "{b}" and "{c}" overlap at one spot, put there in that order'


@given(parsers.parse(THREE))
def _three_overlapping(world, scene, tmp_path, slide, a, b, c):
    scene["shapes"] = Shapes([a, b, c])
    scene["shapes"].bring_in(world.ann, slide, tmp_path)
    _remember_history(world.ann, scene)


# ------------------------------------------------------------------------------------------------- one press
@given(parsers.parse('"{name}" is selected'))
def _selected(world, scene, name):
    scene["shapes"].select(me(world, scene), name)


@when("I choose Format ▸ Arrange ▸ Bring to front")
def _bring_to_front_from_the_menu(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    person.page.click('.menus .title:text-is("Format")')
    person.menu_item("Arrange").hover()
    person.page.locator(".menus .drop [role=menuitem]", has_text=re.compile("^Bring to front", re.I)).first.click()


@then(parsers.parse('"{front}" is drawn over "{b}" and "{c}"'))
@then(parsers.parse('"{front}" is still drawn over "{b}" and "{c}"'))
def _drawn_over(world, scene, front, b, c):
    person = me(world, scene)
    eventually(lambda: _lies_over(person, front, b, c))


@then(parsers.parse('the history has one entry, "{words}"'))
def _one_entry(world, scene, words):
    person = me(world, scene)
    eventually(lambda: equal(len(history(person)) - scene["entries"], 1))
    new = history(person)[scene["entries"]]
    assert words in new, new


@when("I reload the page")
def _reload(world, scene):
    me(world, scene).reopen()


@when("I choose Send to back in the object's menu")
def _send_to_back_from_the_object(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    selected = person.page.locator(f"{OBJECTS['creates']}.selected").inner_text().strip()
    # where it lies alone: where more lie, a right press opens the list of them (D1742)
    person.page.mouse.click(*scene["shapes"].lone_spot(person, selected), button="right")
    menu = person.page.locator(CONTEXT_MENU)
    menu.get_by_role("menuitem", name=re.compile("^Arrange")).click()
    menu.get_by_role("menuitem", name=re.compile("^Send to back", re.I)).click()


@then(parsers.parse('"{back}" is drawn under "{b}" and "{c}"'))
def _drawn_under(world, scene, back, b, c):
    person = me(world, scene)
    eventually(lambda: equal(front_first(person)[-1], back))
    assert {b, c} <= set(front_first(person)[:-1])


@when("I undo")
def _undo(world, scene):
    person = me(world, scene)
    person.page.keyboard.press("Escape")
    person.menu("Edit", "Undo")


@then(parsers.parse('"{front}" is drawn over the other two again'))
def _over_again(world, scene, front):
    person = me(world, scene)
    eventually(lambda: _lies_over(person, front, *[n for n in scene["shapes"].names if n != front]))


# ------------------------------------------------------------------------------------------------ colleagues
@given(parsers.parse('Ben, an editor, has "{document}" open on "{slide}"'))
def _ben_has_it_open(world, document, slide):  # noqa: ARG001 (the first slide, the one a document opens on)
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))


@when(parsers.parse('I bring "{name}" to front'))
def _bring_to_front_by_key(world, scene, name):
    person = me(world, scene)
    scene["shapes"].select(person, name)
    person.page.keyboard.press(BRING_TO_FRONT)


@then(parsers.parse('Ben sees "{front}" drawn over "{b}" and "{c}"'))
def _ben_sees(world, front, b, c):
    ben = world.people["Ben"]
    eventually(lambda: _lies_over(ben, front, b, c))


# ---------------------------------------------------------------------------------------- what is not shown
@when("I open Format ▸ Arrange")
def _open_arrange(world, scene):
    person = me(world, scene)
    person.page.click('.menus .title:text-is("Format")')
    person.menu_item("Arrange").hover()


@then(parsers.parse('"{shown}" is there, and "{not_shown}" is not'))
def _shown_and_not(world, scene, shown, not_shown):
    page = me(world, scene).page
    entries = page.eval_on_selector_all(".menus .drop [role=menuitem]", "els => els.map(e => e.textContent.trim())")
    lowered = [e.lower() for e in entries]
    assert any(e.startswith(shown.lower()) for e in lowered), entries
    assert not any(e.startswith(not_shown.lower()) for e in lowered), entries


@when("I press the key of Bring to front")
def _press_the_key(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    person.page.keyboard.press(BRING_TO_FRONT)


@then(parsers.parse('a notice says "{words}"'))
def _notice(world, scene, words):
    person = me(world, scene)
    eventually(lambda: equal(notices(person), words, within=True))


@then("nothing is added to the history")
def _no_entry(world, scene):
    person = me(world, scene)
    person.page.wait_for_timeout(500)  # what a key would have sent has come back by now
    assert len(history(person)) == scene["entries"], history(person)


@given(parsers.parse('Ann made me a viewer of "{document}"'))
def _made_a_viewer(world, scene, document):  # noqa: ARG001
    ben = world.join("Ben")
    world.ann.share(ben, "viewer")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["me"] = ben


@when(parsers.parse('I select "{name}" and press the key of Bring to front'))
def _select_and_press(world, scene, name):
    person = me(world, scene)
    scene["shapes"].select(person, name)
    _remember_history(person, scene)
    person.page.keyboard.press(BRING_TO_FRONT)


@then(parsers.parse('"{name}" still lies at the back'))
def _still_at_the_back(world, scene, name):
    person = me(world, scene)
    person.page.wait_for_timeout(500)
    assert front_first(person)[-1] == name, front_first(person)
    assert front_first(world.ann)[-1] == name, "and for the owner too"


# ----------------------------------------------------------------------------- the objects that lie at a spot
LIST = "[data-testid=objects-list]"
ROWS = f"{LIST} [role=treeitem]"


def _overlap(person: Person) -> tuple[float, float]:
    """The middle of the spot where all three shapes overlap, in the window."""
    boxes = [shape_of(person, name).bounding_box() for name in ("Back", "Middle", "Front")]
    assert all(boxes)
    left, right = max(b["x"] for b in boxes), min(b["x"] + b["width"] for b in boxes)
    top, bottom = max(b["y"] for b in boxes), min(b["y"] + b["height"] for b in boxes)
    return (left + right) / 2, (top + bottom) / 2


def _rows(person: Person) -> list[str]:
    return person.page.locator(f"{ROWS} .name").all_inner_texts()


def _row(person: Person, name: str):
    return person.page.locator(ROWS).filter(
        has=person.page.locator(".name", has_text=re.compile(f"^{re.escape(name)}$"))
    )


def _open_list_at_overlap(person: Person) -> None:
    x, y = _overlap(person)
    person.page.mouse.click(x, y, button="right")
    person.page.locator(LIST).wait_for()


@when("I press the right button where all three overlap")
def _right_press_at_overlap(world, scene):
    person = me(world, scene)
    scene["selected before"] = selected(person)
    _open_list_at_overlap(person)


@given('the list "Objects here" is open where all three overlap')
@when('I open the list "Objects here" where all three overlap')
def _list_open(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    _open_list_at_overlap(person)


@then('the list "Objects here" opens, and no object\'s menu')
def _list_not_menu(world, scene):
    page = me(world, scene).page
    page.locator(LIST).wait_for()
    assert not page.locator(CONTEXT_MENU).count()


@then(
    parsers.parse('its rows are "{a}", "{b}" and "{c}", in this order, the top one marked FRONT and the last one BACK')
)
def _rows_in_order(world, scene, a, b, c):
    person = me(world, scene)
    eventually(lambda: equal(_rows(person), [a, b, c]))
    ends = person.page.locator(f"{LIST} .end").all_inner_texts()
    assert [e.strip() for e in ends] == ["FRONT", "BACK"], ends


@then(parsers.parse('"{name}" is still the only object selected'))
def _still_only(world, scene, name):
    assert selected(me(world, scene)) == [name]


@when(parsers.parse('I press the right button on a part of "{name}" that covers nothing'))
def _right_press_alone(world, scene, name):
    person = me(world, scene)
    person.page.mouse.click(*scene["shapes"].lone_spot(person, name), button="right")


@then(parsers.parse('the object\'s menu of "{name}" opens'))
def _object_menu(world, scene, name):
    page = me(world, scene).page
    page.locator(CONTEXT_MENU).wait_for()
    assert page.locator(CONTEXT_MENU).get_attribute("aria-label") == "Object menu"
    assert not page.locator(LIST).count(), f"one object lies there, {name}: its menu, not the list"


@then("its Arrange holds Bring to front, Send to back and Objects here…")
def _arrange_holds(world, scene):
    menu = me(world, scene).page.locator(CONTEXT_MENU)
    menu.get_by_role("menuitem", name=re.compile("^Arrange")).click()
    entries = [e.strip().lower() for e in menu.locator(".sub [role=menuitem]").all_inner_texts()]
    for entry in ("bring to front", "send to back", "objects here…"):
        assert any(e.startswith(entry) for e in entries), entries


# ---------------------------------------------------------------------------------------- dragging a row
def _press_row(person: Person, name: str) -> None:
    box = _row(person, name).bounding_box()
    assert box
    person.page.mouse.move(box["x"] + 40, box["y"] + box["height"] / 2)
    person.page.mouse.down()


def _drag_above(person: Person, name: str) -> None:
    box = _row(person, name).bounding_box()
    assert box
    for step in range(1, 6):  # in steps, as a hand moves: the list follows each one
        person.page.mouse.move(box["x"] + 40, box["y"] + box["height"] * (0.45 - step * 0.07))


@given(parsers.parse('I am dragging the row "{row}" above the row "{target}" in the list "Objects here"'))
@when(parsers.parse('I drag the row "{row}" above the row "{target}"'))
def _dragging(world, scene, row, target):
    person = me(world, scene)
    if not person.page.locator(LIST).count():
        _remember_history(person, scene)
        _open_list_at_overlap(person)
    _press_row(person, row)
    _drag_above(person, target)


@then(parsers.parse('a line shows where it would land, and the slide shows "{name}" in front while the line is there'))
def _line_and_preview(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(person.page.locator(f"{ROWS}.line, {ROWS}.line-below").count(), 1))
    eventually(lambda: equal(front_first(person)[0], name))


@when("I let go")
def _let_go(world, scene):
    me(world, scene).page.mouse.up()


@then(parsers.parse('"{name}" is drawn over the other two, and the history has one entry for it'))
def _over_and_one_entry(world, scene, name):
    person = me(world, scene)
    eventually(lambda: _lies_over(person, name, *[n for n in scene["shapes"].names if n != name]))
    eventually(lambda: equal(len(history(person)) - scene["entries"], 1))


@when("I press Esc")
def _press_esc(world, scene):
    me(world, scene).page.keyboard.press("Escape")


@then("the rows and the slide show the order as it was, and nothing is added to the history")
def _as_it_was(world, scene):
    person = me(world, scene)
    eventually(lambda: equal(front_first(person), scene["shapes"].names[::-1]))
    assert person.page.locator(LIST).count(), "the list stays open"
    assert _rows(person) == scene["shapes"].names[::-1]
    assert not person.page.locator(f"{ROWS}.line, {ROWS}.line-below").count()
    person.page.mouse.up()
    person.page.wait_for_timeout(500)
    assert len(history(person)) == scene["entries"], history(person)


@given(parsers.parse('a shape "{name}", elsewhere on the slide, lies between "{a}" and "{b}" in the stack'))
def _far_shape(world, scene, name, a, b):  # noqa: ARG001 (the names say where; the steps below put it there)
    person = me(world, scene)
    Shapes.let_go(person)
    shape = _inserted(person, lambda: person.menu("Insert", "Shape", "Rectangle"))
    box, room = shape.bounding_box(), person.page.locator("[data-testid=slide]").bounding_box()
    assert box and room
    # dragged by its middle to the slide's top right corner, where none of the three lies
    middle = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    _drag(person, middle, (room["x"] + room["width"] - box["width"] / 2 - 20, room["y"] + box["height"] / 2 + 20))
    person.page.keyboard.press("Enter")  # write in it: its words name it
    person.page.keyboard.type(name)
    person.page.keyboard.press("Enter")
    eventually(lambda: equal(front_first(person)[0], name))
    person.page.keyboard.press("Control+Shift+ArrowDown")  # to the back, behind "Back"
    eventually(lambda: equal(front_first(person)[-1], name))
    scene["shapes"].select(person, b)
    person.page.keyboard.press("Control+Shift+ArrowDown")  # and "Back" behind it
    eventually(lambda: equal(front_first(person)[-2:], [name, b]))
    Shapes.let_go(person)


def _ids(person: Person) -> list[str]:
    return person.page.eval_on_selector_all("[data-testid=slide] .obj", "els => els.map(e => e.dataset.id)")


def _inserted(person: Person, insert):
    """What ``insert`` puts on the slide, as the page draws it."""
    known = set(_ids(person))
    insert()
    eventually(lambda: equal(len(_ids(person)), len(known) + 1))
    new = next(i for i in _ids(person) if i not in known)
    return person.page.locator(f'[data-testid=slide] .obj[data-id="{new}"]')


@when(parsers.parse('I drag the row "{row}" to the top of the list "Objects here" where the three overlap'))
def _drag_to_top(world, scene, row):
    person = me(world, scene)
    _remember_history(person, scene)
    _open_list_at_overlap(person)
    _press_row(person, row)
    _drag_above(person, _rows(person)[0])
    person.page.mouse.up()


@then(parsers.parse('"{name}" lies in front of "{a}" and "{b}"'))
def _in_front_of(world, scene, name, a, b):
    person = me(world, scene)

    def in_front() -> None:
        order = front_first(person)
        assert order.index(name) < order.index(a) and order.index(name) < order.index(b), order

    eventually(in_front)


@then(parsers.parse('"{name}" is still the third object of four from the front'))
def _still_third(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(front_first(person).index(name), 2))
    assert len(front_first(person)) == 4


# ---------------------------------------------------------------------------------------- a row and its object
@when(parsers.parse('I point at the row "{name}"'))
def _point_at_row(world, scene, name):
    _row(me(world, scene), name).hover()


@then(parsers.parse('the outline of "{name}" is drawn on the slide, also where the others cover it'))
def _outline_drawn(world, scene, name):
    person = me(world, scene)
    outline = person.page.locator("[data-testid=listed-outline]")
    eventually(lambda: equal(outline.count(), 1))
    drawn, shape = outline.bounding_box(), shape_of(person, name).bounding_box()
    assert drawn and shape
    assert all(abs(drawn[k] - shape[k]) < 2 for k in ("x", "y", "width", "height")), (drawn, shape)


@when(parsers.parse('I press the {button} button on the row "{name}"'))
def _press_on_row(world, scene, button, name):
    _row(me(world, scene), name).click(button=button)


@then(parsers.parse('"{name}" is selected and the list closes'))
def _row_selected(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(selected(person), [name]))
    assert not person.page.locator(LIST).count()


@then(parsers.parse('the object\'s menu of "{name}" opens, the list stays below'))
def _row_menu(world, scene, name):  # noqa: ARG001 (the menu is the object's: its entries are those of one object)
    page = me(world, scene).page
    page.locator(CONTEXT_MENU).wait_for()
    assert page.locator(CONTEXT_MENU).get_attribute("aria-label") == "Object menu"
    assert page.locator(LIST).count()


# ---------------------------------------------------------------------------------------- held by a colleague
@given(parsers.parse('Ben, an editor, has selected "{name}"'))
def _ben_selected(world, scene, name):
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(len(front_first(ben)), 3))
    scene["shapes"].select(ben, name)


@then(parsers.parse('the row "{name}" shows Ben\'s colour and has no grip'))
def _held_row(world, scene, name):
    row = _row(me(world, scene), name)
    eventually(lambda: equal(row.locator(".holder").count(), 1))
    assert "ben" in row.locator(".holder").inner_text().lower()
    assert row.locator(".grip").inner_text().strip() == ""


@when(parsers.parse('I drag the row "{row}" to the top, past "{held}"'))
def _drag_past(world, scene, row, held):  # noqa: ARG001
    person = me(world, scene)
    _press_row(person, row)
    _drag_above(person, _rows(person)[0])
    person.page.mouse.up()


@then(parsers.parse('"{name}" is in front, and "{held}" kept its place'))
def _front_and_kept(world, scene, name, held):
    person = me(world, scene)
    eventually(lambda: equal(front_first(person)[0], name))
    assert front_first(person).index(held) == scene["shapes"].names[::-1].index(held), front_first(person)


# ---------------------------------------------------------------------------------------- by keyboard
@when("I press Shift+F10")
def _shift_f10(world, scene):
    me(world, scene).page.keyboard.press("Shift+F10")


@then(parsers.parse('the list "Objects here" opens for the middle of "{name}", with its row focused'))
def _list_for_selected(world, scene, name):
    person = me(world, scene)
    person.page.locator(LIST).wait_for()
    focused = person.page.evaluate("document.activeElement?.querySelector('.name')?.textContent.trim()")
    assert focused == name, focused
    assert len(_rows(person)) == 3, _rows(person)


@when("I press Alt+↑")
def _alt_up(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    person.page.keyboard.press("Alt+ArrowUp")


@then(parsers.parse('"{name}" is in front, and I hear "{words}"'))
def _in_front_and_said(world, scene, name, words):
    person = me(world, scene)
    eventually(lambda: equal(front_first(person)[0], name))
    eventually(lambda: equal(person.page.locator(f"{LIST} [role=status]").inner_text().strip(), words))


@when("I press Enter")
def _enter(world, scene):
    me(world, scene).page.keyboard.press("Enter")


@then(parsers.parse('the list closes, and "{name}" is selected and drawn over the others'))
def _closed_selected_over(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(person.page.locator(LIST).count(), 0))
    assert selected(person) == [name]
    _lies_over(person, name, *[n for n in scene["shapes"].names if n != name])


# ------------------------------------------------------------------------------------ a picture as large as the slide
def _drag(person: Person, start: tuple[float, float], end: tuple[float, float]) -> None:
    """Press at ``start`` and let go at ``end``, moving in steps as a hand does."""
    person.page.mouse.move(*start)
    person.page.mouse.down()
    for step in range(1, 11):
        person.page.mouse.move(start[0] + (end[0] - start[0]) * step / 10, start[1] + (end[1] - start[1]) * step / 10)
    person.page.mouse.up()


@given("a picture as large as the slide lies behind the three shapes")
def _picture_behind(world, scene):
    person = me(world, scene)
    Shapes.let_go(person)
    picture = _inserted(person, lambda: insert_picture(person))
    slide = person.page.locator("[data-testid=slide]").bounding_box()
    box = picture.bounding_box()
    assert slide and box
    # its top left corner to the slide's, then its bottom right handle to the slide's bottom right corner
    middle = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    _drag(person, middle, (middle[0] - box["x"] + slide["x"], middle[1] - box["y"] + slide["y"]))
    handle = person.page.locator("[data-handle=se]").bounding_box()
    assert handle
    _drag(
        person,
        (handle["x"] + handle["width"] / 2, handle["y"] + handle["height"] / 2),
        (slide["x"] + slide["width"], slide["y"] + slide["height"]),
    )
    person.page.keyboard.press("Control+Shift+ArrowDown")
    eventually(lambda: equal(front_first(person)[-1], ""))  # a picture has no words: it lies at the back
    spot, cover = scene["shapes"].lone_spot(person, "Front"), picture.bounding_box()
    assert (
        cover
        and cover["x"] <= spot[0] <= cover["x"] + cover["width"]
        and cover["y"] <= spot[1] <= cover["y"] + cover["height"]
    )
    Shapes.let_go(person)


@when(parsers.parse('I press the right button on a part of "{name}" that covers nothing else but the picture'))
def _right_press_over_picture(world, scene, name):
    person = me(world, scene)
    person.page.mouse.click(*scene["shapes"].lone_spot(person, name), button="right")


@then(parsers.parse('the list "Objects here" opens with the rows "{name}" and the picture'))
def _rows_with_picture(world, scene, name):
    person = me(world, scene)
    person.page.locator(LIST).wait_for()
    rows = person.page.locator(ROWS)
    eventually(lambda: equal(rows.count(), 2))
    assert _rows(person)[0] == name
    assert rows.nth(1).locator(".kind").inner_text().strip() == "Picture"


# ---------------------------------------------------------------------------------------- stepping through the stack
@given("nothing is selected")
@given("nothing is selected and the slide has the focus")
def _nothing_selected(world, scene):
    person = me(world, scene)
    if person.app == "creates":
        Shapes.let_go(person)  # a press on the slide where nothing lies: nothing selected, the slide has the keys
        eventually(lambda: equal(selected(person), []))
    else:
        person.page.locator(".viewport").click(position={"x": 400, "y": 400})  # a cell far from the pictures


def _choose_select_next(person: Person) -> None:
    person.menu("Edit", "Select Next Object")


@when("I choose Edit ▸ Select next object")
def _select_next(world, scene):
    _choose_select_next(me(world, scene))


@when("I choose it twice more")
def _twice_more(world, scene):
    person = me(world, scene)
    for _ in range(2):
        before = selected(person)
        _choose_select_next(person)
        eventually(lambda before=before: equal(selected(person) != before, True))


@when("I choose it once more")
def _once_more(world, scene):
    _choose_select_next(me(world, scene))


@then(parsers.parse('"{name}" is selected, and the status line says "{words}"'))
def _selected_and_said(world, scene, name, words):
    person = me(world, scene)
    eventually(lambda: equal(selected(person), [name]))
    eventually(lambda: equal(person.page.locator("[data-testid=object-place]").inner_text().strip(), words))


@then(parsers.parse('"{name}" is selected again'))
def _selected_again(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(selected(person), [name]))


@when("I press Tab three times")
def _tab_three_times(world, scene):
    person = me(world, scene)
    scene["tabbed"] = []
    for _ in range(3):
        before = selected(person)
        person.page.keyboard.press("Tab")
        eventually(lambda before=before: equal(selected(person) != before and len(selected(person)) == 1, True))
        scene["tabbed"] += selected(person)


@then(parsers.parse('"{a}", "{b}" and "{c}" were selected in this order'))
def _tabbed_in_order(world, scene, a, b, c):  # noqa: ARG001
    assert scene["tabbed"] == [a, b, c], scene["tabbed"]


# ---------------------------------------------------------------------------------------- computes
PICTURES = ".viewport .object[data-object]"


@given(parsers.parse('a sheet on which a picture "{back}" and a picture "{front}" overlap, put there in that order'))
def _sheet_with_pictures(world, scene, back, front):
    sheets = World(world.browser, world.url)  # a workbook of its own: this feature's document is a presentation
    person = sheets.join("Ann", "computes")
    world.people["Ann's workbook"] = person  # its page is looked after (shot, console) with the scenario's
    person.create()
    for name in (back, front):  # both at the cell selected, so the second lies over the first
        person.menu("Insert", "Image…")
        page = person.page
        page.set_input_files(
            ".modal input[type=file]", files=[{"name": "p.png", "mimeType": "image/png", "buffer": PICTURE}]
        )
        page.wait_for_selector(".modal .preview img")
        page.fill('.modal input[maxlength="300"]', name)
        page.click(".modal button[type=submit]")
        eventually(lambda name=name: equal(any(name in (label or "") for label in _picture_labels(person)), True))
    scene["me"] = person


#: What a screen reader hears of an object: its name, and its description (UX-126: the description is no longer in the
#: name, but what its aria-describedby points at).
SAID = """e => [e.getAttribute('aria-label') || '',
                ...(e.getAttribute('aria-describedby') || '').split(' ').filter(Boolean)
                    .map(id => document.getElementById(id)?.textContent || '')].join(' ')"""


def _picture_labels(person: Person) -> list[str]:
    return person.page.eval_on_selector_all(PICTURES, f"els => els.map({SAID})")


@when("I press Ctrl+Alt+Page Down")
def _ctrl_alt_page_down(world, scene):
    me(world, scene).page.keyboard.press("Control+Alt+PageDown")


@then(parsers.parse('"{name}" is selected'))
def _picture_selected(world, scene, name):
    person = me(world, scene)
    chosen = person.page.locator(f"{PICTURES}.selected")
    eventually(lambda: equal(chosen.count(), 1))
    said = chosen.evaluate(SAID)
    assert name in said, said
