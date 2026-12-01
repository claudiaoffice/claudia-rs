"""The order objects lie in on a slide: the steps of ``claudiaoffice-log/specs/creates/stack-order.feature`` (E10.33,
D1740, D1741).

The three shapes come from a presentation file, as `slide_objects.py` makes them. What lies in front is read from what
a person sees: the page paints the objects in the order they are in the page (the last one on top), and at the spot
where all three overlap the page shows the one in front.
"""

from __future__ import annotations

import re

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import Shapes, equal, front_first, history, notices, seen_on_top
from things import OBJECTS

scenarios("../../../claudiaoffice-log/specs/creates/stack-order.feature")

CONTEXT_MENU = "[role=menu]:not(.menus [role=menu])"
BRING_TO_FRONT = "Control+Alt+Shift+Home"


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
    scene["shapes"].press_on(person, selected, button="right")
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
