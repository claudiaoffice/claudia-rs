"""The steps of ``specs/creates/object-names.feature`` (E10.35, D1752): a selected object wears its name as a chip on
its frame, the objects list shows it in each row, and a click on the name opens a field to change it. The rules are the
server's (``rename_thing``, E1.13); these steps read a name where a person reads it: on the chip, in a row of the list,
in the ``#`` list of the chat, in the history.

The slide is a presentation brought in as a PowerPoint file: a picture "Picture 1" and a shape "Shape 1" that overlap,
and a second slide "Agenda", so that a name another thing has can be tried.
"""

from __future__ import annotations

import io
import re

import pytest
from conftest import Person, World, eventually
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.util import Inches
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import SLIDE_NS, equal, notices
from test_names import CHAT, OPTIONS, REFERENCES, SLIDE_TABS, hash_list, history, leave_chat
from things import PICTURE

scenarios("../../../claudiaoffice-log/specs/creates/object-names.feature")

SLIDE = "[data-testid=slide]"
OBJECTS = f"{SLIDE} .obj"
CHIP = "[data-testid=name-chip]"
LIST = "[data-testid=objects-list]"
ROWS = f"{LIST} [role=treeitem]"
ENTRY = "[data-testid=name-entry]"


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def scene() -> dict:
    return {}


def me(world, scene) -> Person:
    return scene.get("me") or world.ann


# ------------------------------------------------------------------------------------------------- the slide
def _file(slide: str, picture: str, shape: str) -> bytes:
    """A presentation: on ``slide`` a picture and, over its right part, a shape; and a second slide "Agenda"."""
    deck = Presentation()
    first = deck.slides.add_slide(deck.slide_layouts[6])
    first._element.find(f"{SLIDE_NS}cSld").set("name", slide)  # noqa: SLF001 (python-pptx has no setter)
    drawn = first.shapes.add_picture(io.BytesIO(PICTURE), Inches(1), Inches(1.5), Inches(3), Inches(2))
    drawn.name = picture
    box = first.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(2.5), Inches(2.2), Inches(3), Inches(2))
    box.name = shape
    box.text_frame.text = shape
    second = deck.slides.add_slide(deck.slide_layouts[6])
    second._element.find(f"{SLIDE_NS}cSld").set("name", "Agenda")  # noqa: SLF001
    out = io.BytesIO()
    deck.save(out)
    return out.getvalue()


def _picture(person: Person):
    return person.page.locator(OBJECTS).filter(has=person.page.locator("img")).first


def _shape(person: Person):
    return person.page.locator(OBJECTS).filter(has_not=person.page.locator("img")).first


def _object(person: Person, which: str):
    return _picture(person) if which in ("Picture 1", "the picture") else _shape(person)


def _own_spot(person: Person, which: str) -> tuple[float, float]:
    """A point of the picture's left part or the shape's right part: where the other does not lie."""
    box = _object(person, which).bounding_box()
    assert box
    if which in ("Picture 1", "the picture"):
        return box["x"] + box["width"] * 0.2, box["y"] + box["height"] * 0.3
    return box["x"] + box["width"] * 0.85, box["y"] + box["height"] * 0.7


def _overlap(person: Person) -> tuple[float, float]:
    a, b = _picture(person).bounding_box(), _shape(person).bounding_box()
    assert a and b
    return (max(a["x"], b["x"]) + min(a["x"] + a["width"], b["x"] + b["width"])) / 2, (
        max(a["y"], b["y"]) + min(a["y"] + a["height"], b["y"] + b["height"])
    ) / 2


def _select(person: Person, which: str) -> None:
    person.page.mouse.click(*_own_spot(person, which))
    eventually(lambda: equal(person.page.locator(CHIP).count(), 1))


def _chip_name(person: Person) -> str:
    return person.page.locator(f"{CHIP} [data-testid=name-button], {CHIP} [data-testid=name-text]").inner_text().strip()


def _let_go(person: Person) -> None:
    """A press on the slide where nothing lies: nothing selected."""
    box = person.page.locator(SLIDE).bounding_box()
    assert box
    person.page.mouse.click(box["x"] + box["width"] - 20, box["y"] + box["height"] - 20)


def _open_list(person: Person) -> None:
    if not person.page.locator(LIST).count():
        person.page.mouse.click(*_overlap(person), button="right")
    person.page.locator(LIST).wait_for()


def _row(person: Person, name: str):
    """The row of the list whose name is ``name``, shown or being changed."""
    return person.page.locator(ROWS).filter(
        has=person.page.locator(
            f"[data-testid=name-button]:text-is('{name}'), [data-testid=name-text]:text-is('{name}')"
        )
    )


def _row_names(person: Person) -> list[str]:
    return person.page.locator(f"{ROWS} [data-testid=name-button], {ROWS} [data-testid=name-text]").all_inner_texts()


def _name_of(person: Person, which: str) -> str:
    """The name of the picture or the shape, as its chip shows it once it is selected."""
    _select(person, which)
    name = _chip_name(person)
    _let_go(person)
    return name


def _open_chip_field(person: Person, which: str) -> None:
    _select(person, which)
    person.page.locator(f"{CHIP} [data-testid=name-button]").click()
    person.page.locator(f"{CHIP} {ENTRY}").wait_for()


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    world.join("Ann", "creates")


PLACED = 'on its slide "{slide}" lie a picture "{picture}" and a shape "{shape}", overlapping at one spot'


@given(parsers.parse(PLACED))
def _placed(world, tmp_path, slide, picture, shape):
    ann = world.ann
    target = tmp_path / "names.pptx"
    target.write_bytes(_file(slide, picture, shape))
    ann.page.goto(ann.url + "/" + ann.query, wait_until="domcontentloaded")
    ann.page.set_input_files("input[type=file]", str(target))
    ann.page.locator("input[name=import-name]").wait_for(timeout=20000)
    ann.finish_import()
    ann.wait_until_open(timeout=30000)
    eventually(lambda: equal(ann.page.locator(OBJECTS).count(), 2))


# ------------------------------------------------------------------------------------------------- the chip
@when(parsers.parse('I select "{which}"'))
def _select_step(world, scene, which):
    _select(me(world, scene), which)


@then(parsers.parse('its name "{name}" shows above the top-left corner of its frame'))
def _chip_shown(world, scene, name):
    page = me(world, scene).page
    assert _chip_name(me(world, scene)) == name
    chip, frame = page.locator(CHIP).bounding_box(), page.locator("[data-testid=selected-frame]").bounding_box()
    assert chip and frame
    assert chip["y"] + chip["height"] <= frame["y"] + 1, (chip, frame)
    assert abs(chip["x"] - frame["x"]) <= 2, (chip, frame)


@when(parsers.parse('I click the name and type "{name}" and press Enter'))
def _rename_on_chip(world, scene, name):
    person = me(world, scene)
    scene["entries"] = len(history(person))
    person.page.locator(f"{CHIP} [data-testid=name-button]").click()
    person.page.locator(f"{CHIP} {ENTRY}").wait_for()
    person.page.keyboard.type(name)
    person.page.keyboard.press("Enter")


@then(
    parsers.parse(
        'the picture is called "{name}" on its frame, in the list "Objects here" and in the # list of the chat'
    )
)
def _called_everywhere(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(_chip_name(person), name))
    _open_list(person)
    assert name in _row_names(person), _row_names(person)
    person.page.keyboard.press("Escape")
    assert name in [offered.split(" · ")[0] for offered in hash_list(person, name[:2])]


@then(parsers.parse('the history has one entry "{words}"'))
def _one_entry(world, scene, words):
    person = me(world, scene)
    eventually(lambda: equal(len(history(person)) - scene["entries"], 1))
    assert words in history(person)[-1], history(person)[-1]


@when("I undo")
def _undo(world, scene):
    me(world, scene).menu("Edit", "Undo")


@then(parsers.parse('the picture is called "{name}" again'))
def _called_again(world, scene, name):
    eventually(lambda: equal(_name_of(me(world, scene), "the picture"), name))


# ------------------------------------------------------------------------------------------------- the list
@given('the list "Objects here" is open where the two objects overlap')
def _list_open(world, scene):
    _open_list(me(world, scene))


@when(parsers.parse('I click the name in the row "{name}"'))
def _click_row_name(world, scene, name):
    _row(me(world, scene), name).locator("[data-testid=name-button]").click()


@then("a field opens in the row with the whole name selected")
def _field_selected(world, scene):
    page = me(world, scene).page
    entry = page.locator(f"{ROWS} {ENTRY}")
    eventually(lambda: equal(entry.count(), 1))
    chosen = entry.evaluate("e => [e.selectionStart, e.selectionEnd, e.value.length]")
    assert chosen[0] == 0 and chosen[1] == chosen[2], chosen


@when(parsers.parse('I type "{name}" and press Tab'))
def _type_tab(world, scene, name):
    page = me(world, scene).page
    page.keyboard.type(name)
    page.keyboard.press("Tab")


@then(parsers.parse('the shape is called "{name}", and the field of the row "{other}" is open'))
def _shape_called_next_open(world, scene, name, other):
    page = me(world, scene).page
    eventually(lambda: equal(name in _row_names(me(world, scene)), True))
    entry = page.locator(f"{ROWS} {ENTRY}")
    eventually(lambda: equal(entry.count(), 1))
    assert entry.input_value() == other


# ------------------------------------------------------------------------------------------------- refused, left
@given(parsers.parse('the second slide is called "{name}"'))
def _second_slide(world, name):
    tabs = world.ann.page.locator(SLIDE_TABS)
    eventually(lambda: equal(name in [t.strip() for t in tabs.all_inner_texts()], True))


@when(parsers.parse('I click the name on the chip of "{which}" and type "{typed}" and press Enter'))
def _taken_name(world, scene, which, typed):
    person = me(world, scene)
    scene["entries"] = len(history(person))
    _open_chip_field(person, which)
    person.page.keyboard.type(typed)
    person.page.keyboard.press("Enter")


@then(parsers.parse('I am told that the slide "{name}" has that name already'))
def _told_taken(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(any(name in n for n in notices(person)), True))


@then(parsers.parse('the field is still open with "{typed}"'))
def _still_open(world, scene, typed):
    assert me(world, scene).page.locator(f"{CHIP} {ENTRY}").input_value() == typed


@then(parsers.parse('the picture is still called "{name}"'))
def _still_called(world, scene, name):
    person = me(world, scene)
    assert len(history(person)) == scene["entries"], "nothing was renamed"
    person.page.keyboard.press("Escape")  # the field closes; the chip shows the name it has
    eventually(lambda: equal(_chip_name(person), name))


@given(parsers.re(r'the field on the chip of "(?P<which>[^"]+)" is open and I have typed "(?P<typed>[^"]*)"$'))
def _typed_in_field(world, scene, which, typed):
    person = me(world, scene)
    _open_chip_field(person, which)
    person.page.keyboard.press("Backspace")  # the whole name is selected: it goes
    person.page.keyboard.type(typed)


@given(parsers.parse('the field on the chip of "{which}" is open'))
def _field_open(world, scene, which):
    _open_chip_field(me(world, scene), which)


@when("I press Esc")
def _esc(world, scene):
    me(world, scene).page.keyboard.press("Escape")


@when("I click elsewhere")
def _click_elsewhere(world, scene):
    _let_go(me(world, scene))


@then(parsers.re(r'the picture is called "(?P<name>[^"]*)"$'))
def _picture_called(world, scene, name):
    eventually(lambda: equal(_name_of(me(world, scene), "the picture"), name))


@then(parsers.parse('the picture is called "{name}", and a notice says a name is not empty'))
def _called_and_told(world, scene, name):
    person = me(world, scene)
    eventually(lambda: equal(any("empty" in n for n in notices(person)), True))
    _picture_called(world, scene, name)


@when(parsers.parse("I type a name of {count:d} characters"))
def _type_long(world, scene, count):
    person = me(world, scene)
    person.page.keyboard.type("x" * count)
    scene["typed"] = count


@then(parsers.parse('a counter shows "{words}"'))
def _counter(world, scene, words):
    counter = me(world, scene).page.locator(f"{CHIP} [data-testid=name-count]")
    eventually(lambda: equal(counter.inner_text().strip(), words))


@then(parsers.parse("the field takes no more than {limit:d} characters"))
def _no_more(world, scene, limit):
    page = me(world, scene).page
    page.keyboard.type("y" * 20)
    assert len(page.locator(f"{CHIP} {ENTRY}").input_value()) == limit


# ------------------------------------------------------------------------------------------------- a new group's name
MADE = 'I have just made "{group}" by dropping "{dragged}" on "{target}" in the list "Objects here"'


@given(parsers.parse(MADE))
def _just_made(world, scene, group, dragged, target):
    person = me(world, scene)
    _open_list(person)
    start, end = _row(person, dragged).bounding_box(), _row(person, target).bounding_box()
    assert start and end
    person.page.mouse.move(start["x"] + 30, start["y"] + start["height"] / 2)
    person.page.mouse.down()
    for step in range(1, 9):
        y0, y1 = start["y"] + start["height"] / 2, end["y"] + end["height"] / 2
        person.page.mouse.move(start["x"] + 30, y0 + (y1 - y0) * step / 8)
    person.page.wait_for_timeout(700)
    person.page.mouse.up()
    eventually(lambda: equal(group in _row_names(person), True))


@when(parsers.parse('I click the name in the row "{name}" and type "{typed}" and press Enter'))
def _rename_row(world, scene, name, typed):
    person = me(world, scene)
    _row(person, name).locator("[data-testid=name-button]").click()
    person.page.locator(f"{ROWS} {ENTRY}").wait_for()
    person.page.keyboard.type(typed)
    person.page.keyboard.press("Enter")


@then(parsers.parse('the group is called "{name}"'))
def _group_called(world, scene, name):
    eventually(lambda: equal(name in _row_names(me(world, scene)), True))


# ------------------------------------------------------------------------------------------------- F2
@given(parsers.parse('the list "Objects here" is open with the row "{name}" focused'))
def _list_focused(world, scene, name):
    person = me(world, scene)
    _open_list(person)
    _row(person, name).focus()


@when("I press F2")
def _f2(world, scene):
    me(world, scene).page.keyboard.press("F2")


@then(parsers.parse('the field of the row "{name}" opens'))
def _row_field(world, scene, name):
    entry = me(world, scene).page.locator(f"{ROWS} {ENTRY}")
    eventually(lambda: equal(entry.count(), 1))
    assert entry.input_value() == name


@when(parsers.parse('I close the list, select "{which}" on the slide and press F2'))
def _close_select_f2(world, scene, which):
    person = me(world, scene)
    person.page.keyboard.press("Escape")  # the field
    person.page.keyboard.press("Escape")  # the list
    eventually(lambda: equal(person.page.locator(LIST).count(), 0))
    _select(person, which)
    person.page.keyboard.press("F2")


@then(parsers.parse('I am writing in the words of "{which}", and no name field is open'))
def _writing(world, scene, which):  # noqa: ARG001 (the shape is the one with words)
    page = me(world, scene).page
    eventually(lambda: equal(page.locator(f"{SLIDE} [contenteditable]").count(), 1))
    assert not page.locator(ENTRY).count()


# ------------------------------------------------------------------------------------------------- the chat
@given(parsers.parse('I wrote "#{name} is too large" in the chat'))
def _wrote_reference(world, scene, name):
    page = me(world, scene).page
    page.click(CHAT)
    page.keyboard.type("#" + name)
    page.wait_for_selector(f'{OPTIONS}:has-text("{name}")')
    page.keyboard.press("Enter")
    page.keyboard.type(" is too large")
    page.keyboard.press("Enter")
    page.wait_for_selector(f'{REFERENCES}:text-is("#{name}")')
    leave_chat(me(world, scene))


@when(parsers.parse('I rename "{which}" to "{name}" on its chip'))
def _rename_chip(world, scene, which, name):
    person = me(world, scene)
    _open_chip_field(person, which)
    person.page.keyboard.type(name)
    person.page.keyboard.press("Enter")
    eventually(lambda: equal(_chip_name(person), name))


@then(parsers.parse('the message reads "#{name} is too large", and pressing the reference still points at the picture'))
def _reference_follows(world, scene, name):
    person = me(world, scene)
    page = person.page
    _let_go(person)
    reference = page.locator(REFERENCES).last
    eventually(lambda: equal(reference.inner_text().strip(), "#" + name))
    assert re.search(f"#{re.escape(name)}\\s+is too large", reference.locator("xpath=..").inner_text())
    reference.click()
    eventually(lambda: equal("pointed" in (_picture(person).get_attribute("class") or ""), True))


# ------------------------------------------------------------------------------------------------- held, viewed, heard
@given(parsers.parse('Ben, an editor, has selected "{which}"'))
def _ben_selected(world, scene, which):
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(ben.page.locator(OBJECTS).count(), 2))
    _select(ben, which)


@when(parsers.parse('I point at the name of "{name}" in the list "Objects here"'))
def _point_at_name(world, scene, name):
    person = me(world, scene)
    _open_list(person)
    row = _row(person, name)
    eventually(lambda: equal(row.locator(".holder").count(), 1))
    row.locator("[data-testid=name-text]").hover()


@then("the name shows no pencil, and I am told that Ben holds it")
def _no_pencil(world, scene):
    page = me(world, scene).page
    held = page.locator(f"{ROWS} [data-testid=name-text]")
    assert held.count() == 1 and not page.locator(f"{ROWS}:has(.holder) [data-testid=name-button]").count()
    assert "ben" in (held.get_attribute("title") or "").lower()
    assert "ben" in page.locator(f"{ROWS} .holder").inner_text().lower()


@given(parsers.parse('Ann made me a viewer of "{document}"'))
def _made_a_viewer(world, scene, document):  # noqa: ARG001
    ben = world.join("Ben")
    world.ann.share(ben, "viewer")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: equal(ben.page.locator(OBJECTS).count(), 2))
    scene["me"] = ben


@then(parsers.parse('its chip shows "{name}" as text that does not open a field'))
def _chip_text(world, scene, name):
    page = me(world, scene).page
    assert page.locator(f"{CHIP} [data-testid=name-text]").inner_text().strip() == name
    assert not page.locator(f"{CHIP} [data-testid=name-button]").count()
    page.locator(f"{CHIP} [data-testid=name-text]").click()
    assert not page.locator(ENTRY).count()


@when(parsers.parse('I select "{which}" and move the focus to its chip'))
def _focus_chip(world, scene, which):
    person = me(world, scene)
    _select(person, which)
    person.page.locator(f"{CHIP} [data-testid=name-button]").focus()


@then(parsers.parse('a screen reader says "{words}, button"'))
def _said(world, scene, words):
    focused = me(world, scene).page.evaluate(
        "() => [document.activeElement.tagName, document.activeElement.getAttribute('aria-label')]"
    )
    assert focused == ["BUTTON", words], focused
