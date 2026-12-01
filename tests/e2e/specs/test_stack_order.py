"""The order objects lie in on a slide: the steps of ``claudiaoffice-log/specs/creates/stack-order.feature`` (E10.33,
D1740, D1741).

The three shapes come from a presentation file, as a person would bring one: "Back", "Middle" and "Front", each with
its name as its words, put on the slide in that order, so that a file lists them back to front. They overlap at one
spot, and each has a corner that nothing else covers, where a press selects it whatever lies in front of the others.

What lies in front is read from what a person sees: the page paints the objects in the order they are in the page
(the last one on top), and at the spot where all three overlap the page shows the one in front.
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
from things import OBJECTS

scenarios("../../../claudiaoffice-log/specs/creates/stack-order.feature")

ENTRIES = "ol.log > li.entry"
CONTEXT_MENU = "[role=menu]:not(.menus [role=menu])"
BRING_TO_FRONT = "Control+Alt+Shift+Home"
#: Where each shape lies, in inches: (left, top), all 3 wide and 2 high. All three overlap at (3..4, 2..3).
PLACES = {"Back": (1, 1), "Middle": (2, 1.5), "Front": (3, 2)}
#: Where on each shape a press reaches it and nothing else, from its top left, in pixels of the page: Back's top left,
#: Middle's top right, Front's bottom right.
OWN_CORNER = {"Back": ("left", "top"), "Middle": ("right", "top"), "Front": ("right", "bottom")}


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


# --------------------------------------------------------------------------------------------------- the slide
def _three_shapes(slide_name: str, names: list[str]) -> bytes:
    """A presentation of one slide called ``slide_name``, with a rectangle for each of ``names``, in that order."""
    presentation = Presentation()
    slide = presentation.slides.add_slide(presentation.slide_layouts[6])
    slide._element.find("{http://schemas.openxmlformats.org/presentationml/2006/main}cSld").set("name", slide_name)  # noqa: SLF001
    for name in names:
        left, top = PLACES[name]
        shape = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(left), Inches(top), Inches(3), Inches(2))
        shape.name = name
        shape.text_frame.text = name
    out = io.BytesIO()
    presentation.save(out)
    return out.getvalue()


def _front_first(person: Person) -> list[str]:
    """The words of the slide's objects in the order a person sees them lie, the front one first."""
    painted = person.page.eval_on_selector_all(
        OBJECTS["creates"], "els => els.map(e => e.querySelector('.words')?.textContent.trim() ?? '')"
    )
    return painted[::-1]


def _seen_on_top(person: Person) -> str:
    """The words of the object a person sees at the middle of the spot where all the objects overlap."""
    return person.page.evaluate(
        """sel => {
            const rects = [...document.querySelectorAll(sel)].map(e => e.getBoundingClientRect())
            const left = Math.max(...rects.map(r => r.left)), right = Math.min(...rects.map(r => r.right))
            const top = Math.max(...rects.map(r => r.top)), bottom = Math.min(...rects.map(r => r.bottom))
            if (left >= right || top >= bottom) return 'they do not overlap'
            const hit = document.elementFromPoint((left + right) / 2, (top + bottom) / 2)?.closest('.obj')
            return hit?.querySelector('.words')?.textContent.trim() ?? 'nothing'
        }""",
        OBJECTS["creates"],
    )


def _object(person: Person, name: str):
    return person.page.locator(OBJECTS["creates"]).filter(has_text=re.compile(f"^{re.escape(name)}$"))


def _press_on(person: Person, name: str, button: str = "left") -> None:
    """Press on the corner of ``name`` that nothing else covers."""
    shape = _object(person, name)
    box = shape.bounding_box()
    assert box, f"{name} is not on the slide"
    across, down = OWN_CORNER[name]
    x = 6 if across == "left" else box["width"] - 6
    y = 6 if down == "top" else box["height"] - 6
    shape.click(position={"x": x, "y": y}, button=button)


def _select(person: Person, name: str) -> None:
    person.page.keyboard.press("Escape")
    _press_on(person, name)
    eventually(lambda: _equal(_object(person, name).get_attribute("class") or "", "selected", within=True))


def _equal(got, want, *, within: bool = False) -> None:
    assert (want in got) if within else (got == want), f"{got!r}, not {want!r}"


def _lies_over(person: Person, front: str, *others: str) -> None:
    order = _front_first(person)
    assert all(order.index(front) < order.index(other) for other in others), order
    if order[0] == front:  # in front of everything: it is what the spot shows
        assert _seen_on_top(person) == front, _seen_on_top(person)


def _history(person: Person) -> list[str]:
    return person.page.eval_on_selector_all(ENTRIES, "els => els.map(e => e.innerText.replace(/\\s+/g, ' ').trim())")


def _remember_history(person: Person, scene: dict) -> None:
    scene["entries"] = len(_history(person))


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    world.join("Ann", "creates")


THREE = 'on its slide "{slide}" the shapes "{a}", "{b}" and "{c}" overlap at one spot, put there in that order'


@given(parsers.parse(THREE))
def _three_overlapping(world, scene, tmp_path, slide, a, b, c):
    ann = world.ann
    target = tmp_path / "pitch.pptx"
    target.write_bytes(_three_shapes(slide, [a, b, c]))
    ann.page.goto(ann.url + "/" + ann.query, wait_until="domcontentloaded")
    ann.page.set_input_files("input[type=file]", str(target))
    ann.page.locator("input[name=import-name]").wait_for(timeout=20000)
    ann.finish_import()
    ann.wait_until_open(timeout=30000)
    eventually(lambda: _equal(_front_first(ann), [c, b, a]))
    _remember_history(ann, scene)


# ------------------------------------------------------------------------------------------------- one press
@given(parsers.parse('"{name}" is selected'))
def _selected(world, scene, name):
    _select(me(world, scene), name)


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
    eventually(lambda: _equal(len(_history(person)) - scene["entries"], 1))
    new = _history(person)[scene["entries"]]
    assert words in new, new


@when("I reload the page")
def _reload(world, scene):
    me(world, scene).reopen()


@when("I choose Send to back in the object's menu")
def _send_to_back_from_the_object(world, scene):
    person = me(world, scene)
    _remember_history(person, scene)
    selected = person.page.locator(f"{OBJECTS['creates']}.selected").inner_text().strip()
    _press_on(person, selected, button="right")
    menu = person.page.locator(CONTEXT_MENU)
    menu.get_by_role("menuitem", name=re.compile("^Arrange")).click()
    menu.get_by_role("menuitem", name=re.compile("^Send to back", re.I)).click()


@then(parsers.parse('"{back}" is drawn under "{b}" and "{c}"'))
def _drawn_under(world, scene, back, b, c):
    person = me(world, scene)
    eventually(lambda: _equal(_front_first(person)[-1], back))
    assert {b, c} <= set(_front_first(person)[:-1])


@when("I undo")
def _undo(world, scene):
    person = me(world, scene)
    person.page.keyboard.press("Escape")
    person.menu("Edit", "Undo")


@then(parsers.parse('"{front}" is drawn over the other two again'))
def _over_again(world, scene, front):
    person = me(world, scene)
    eventually(lambda: _lies_over(person, front, *[n for n in PLACES if n != front]))


# ------------------------------------------------------------------------------------------------ colleagues
@given(parsers.parse('Ben, an editor, has "{document}" open on "{slide}"'))
def _ben_has_it_open(world, document, slide):  # noqa: ARG001 (the first slide, the one a document opens on)
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: _equal(len(_front_first(ben)), 3))


@when(parsers.parse('I bring "{name}" to front'))
def _bring_to_front_by_key(world, scene, name):
    person = me(world, scene)
    _select(person, name)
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
    # a notice that comes while another is still shown takes its place in the same box, which the page's list of
    # notices (conftest) has already counted: what the boxes show now is read as well
    eventually(lambda: _equal(person.notices() + person.page.locator(".toast").all_inner_texts(), words, within=True))


@then("nothing is added to the history")
def _no_entry(world, scene):
    person = me(world, scene)
    person.page.wait_for_timeout(500)  # what a key would have sent has come back by now
    assert len(_history(person)) == scene["entries"], _history(person)


@given(parsers.parse('Ann made me a viewer of "{document}"'))
def _made_a_viewer(world, scene, document):  # noqa: ARG001
    ben = world.join("Ben")
    world.ann.share(ben, "viewer")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: _equal(len(_front_first(ben)), 3))
    scene["me"] = ben


@when(parsers.parse('I select "{name}" and press the key of Bring to front'))
def _select_and_press(world, scene, name):
    person = me(world, scene)
    _select(person, name)
    _remember_history(person, scene)
    person.page.keyboard.press(BRING_TO_FRONT)


@then(parsers.parse('"{name}" still lies at the back'))
def _still_at_the_back(world, scene, name):
    person = me(world, scene)
    person.page.wait_for_timeout(500)
    assert _front_first(person)[-1] == name, _front_first(person)
    assert _front_first(world.ann)[-1] == name, "and for the owner too"
