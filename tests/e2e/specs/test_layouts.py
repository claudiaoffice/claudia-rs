"""Slides follow layouts: the steps of ``claudiaoffice-log/specs/creates/layouts.feature`` (E10.5).

What a person does is done in the browser: the layout chip in the tool bar, the + that adds a slide. The layouts a
presentation has, its slides and what they hold are put there over the wire as the person's own second connection
(``layout_lab.Lab``), and read back the same way, in slide units.

Scenarios whose steps have no code yet skip and say which step: the offer on a slide, its preview and the strip come
with the next slices of E10.5.
"""

from __future__ import annotations

from collections.abc import Iterator

import pytest
from conftest import Person, World, eventually
from layout_lab import PLACES, Lab, quoted
from pytest_bdd import given, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/creates/layouts.feature")

CHIP = "[data-testid=layout-picker]"
#: Where the free text box of a scenario lies, in slide units: (x, y, w, h), apart from every placeholder.
FREE = (1200, 820, 300, 60)


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def lab(world: World) -> Iterator[Lab]:
    made = Lab(world)
    yield made
    made.close()


# -- the page ------------------------------------------------------------------------------------------------------


def chip(person: Person) -> str:
    return person.page.locator(CHIP).inner_text().replace("▾", "").strip()


def choose_layout(person: Person, layout: str) -> None:
    """Open the layout chip and choose ``layout`` (an id) in its list."""
    person.page.locator(CHIP).click()
    person.page.locator(f'[role=listbox] [data-layout="{layout}"]').click()


def frame_of(o: dict) -> tuple:
    return (o["anchor"]["x"], o["anchor"]["y"], o["w"], o["h"])


def _same(got, want) -> None:
    assert got == want, f"{got!r} is not {want!r}"


def bound_on(lab: Lab, slide: str) -> dict[str, dict]:
    """The objects of ``slide`` that take a placeholder, by the purpose of that placeholder."""
    placeholders = {
        o["id"]: o["anchor"]["purpose"]
        for layout in lab.listed()
        for o in lab.wire.ok("layout", layout=layout["id"])["objects"]
        if o["anchor"].get("purpose")
    }
    return {
        placeholders[o["anchor"]["bound_to_placeholder"]]: o
        for o in lab.slide_objects(slide).values()
        if o["anchor"].get("bound_to_placeholder") in placeholders
    }


def words(o: dict) -> str:
    return (o.get("paragraph") or {}).get("text", "")


# -- the start -----------------------------------------------------------------------------------------------------


@when("I start a new presentation without choosing a template")
def _new_presentation(lab: Lab) -> None:
    lab.ann.wait_until_open()  # the lab made it: a server with only the basic template asks for none


@then("it has one slide")
def _one_slide(lab: Lab) -> None:
    assert len(lab.slides()) == 1
    assert lab.ann.page.locator("[aria-label=slides] [role=tab]").count() == 1


@then(quoted('the slide follows the layout "{name:Q}", which has no placeholder'))
def _follows_basic(lab: Lab, name: str) -> None:
    eventually(lambda: _same(chip(lab.ann), name))
    (slide,) = lab.slides()
    layout = lab.wire.ok("slide", slide=slide)["layout"]
    assert not any(o["anchor"].get("purpose") for o in lab.wire.ok("layout", layout=layout)["objects"])


@given(quoted('a presentation whose second slide follows the layout "{name:Q}"'))
def _second_follows(lab: Lab, name: str) -> None:
    layout = lab.layout(name, "Compare two things")
    lab.wire.ok("add_slide")
    lab.wire.ok("set_slide_layout", slide=lab.slides()[1], layout=layout)
    lab.show_in_page(2)


@when("I add a slide after the second one")
def _add_slide(lab: Lab) -> None:
    lab.remembered["before"] = lab.slides()
    lab.ann.page.locator("[aria-label=slides] button.add").click()


@then(quoted('the new slide follows "{name:Q}"'))
def _new_follows(lab: Lab, name: str) -> None:
    def added() -> None:
        new = [s for s in lab.slides() if s not in lab.remembered["before"]]
        assert len(new) == 1, f"no new slide yet: {lab.slides()}"
        _same(lab.wire.ok("slide", slide=new[0])["layout"], lab.layouts[name])
        assert set(bound_on(lab, new[0])) == {"Title", "Left list", "Right list"}, "it has its boxes to fill in"

    eventually(added)


# -- choosing a layout ---------------------------------------------------------------------------------------------


@given(quoted('a slide on the layout "{name:Q}" with a free text box'))
def _basic_with_free_box(lab: Lab, name: str) -> None:
    assert name == "Basic", "a new presentation's slide is on Basic"
    lab.layout("Two lists", "Compare two things")
    x, y, w, h = FREE
    made = lab.wire.ok("add_object", slide=lab.slides()[0], kind="text", x=x, y=y, w=w, h=h)
    lab.remembered["free"] = made["object"]
    lab.show_in_page(1)


@when(quoted('I choose the layout "{name:Q}" for it'))
def _choose(lab: Lab, name: str) -> None:
    choose_layout(lab.ann, lab.layouts[name])
    eventually(lambda: _same(chip(lab.ann), name))


@then("the slide has a title and two list boxes to fill in")
def _boxes_to_fill(lab: Lab) -> None:
    slide = lab.slides()[0]

    def filled_in() -> None:
        boxes = bound_on(lab, slide)
        _same(set(boxes), {"Title", "Left list", "Right list"})
        for purpose, box in boxes.items():
            assert words(box) == "", f"the {purpose} box is not empty"
            _same(frame_of(box), PLACES[purpose])

    eventually(filled_in)
    for box in bound_on(lab, slide).values():  # the page draws them, with the placeholder's hint
        eventually(lambda box=box: _same(lab.ann.page.locator(f'.objects .obj[data-id="{box["id"]}"]').count(), 1))


@then("the free text box is still where it was")
def _free_box_stays(lab: Lab) -> None:
    free = lab.slide_objects(lab.slides()[0])[lab.remembered["free"]]
    _same(frame_of(free), FREE)
    assert not free["anchor"].get("bound_to_placeholder")


# -- boxes follow the placeholder with the same purpose ------------------------------------------------------------


@given(quoted('a slide on "{name:Q}" with text in the title and in the left list'))
def _filled_slide(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=1)
    lab.layout("Title and one list", "One idea, in words", purposes=("Title", "List"))
    boxes = bound_on(lab, lab.slides()[0])
    lab.wire.ok("set_text", id=boxes["Title"]["id"], text="Quarterly results")
    lab.wire.ok("set_text", id=boxes["Left list"]["id"], text="Revenue up 12 %")
    lab.remembered.update(title=boxes["Title"]["id"], left=boxes["Left list"]["id"], right=boxes["Right list"]["id"])
    lab.show_in_page(1)


@then("the text in the title is in the title of the new layout")
def _title_follows(lab: Lab) -> None:
    slide = lab.slides()[0]
    eventually(lambda: _same(bound_on(lab, slide)["Title"]["id"], lab.remembered["title"]))
    title = bound_on(lab, slide)["Title"]
    _same(words(title), "Quarterly results")
    placeholder = next(
        o for o in lab.layout_objects("Title and one list").values() if o["anchor"].get("purpose") == "Title"
    )
    _same(frame_of(title), frame_of(placeholder))


@then(
    "the text in the left list is in the list of the new layout if that has the same purpose, otherwise it is a free"
    " box where it was"
)
def _left_list_free(lab: Lab) -> None:
    slide = lab.slides()[0]
    objects = lab.slide_objects(slide)
    left = objects[lab.remembered["left"]]
    assert not left["anchor"].get("bound_to_placeholder"), "no List of that purpose: a free box"
    _same(frame_of(left), PLACES["Left list"])
    _same(words(left), "Revenue up 12 %")
    assert lab.remembered["right"] not in objects, "the empty right list went"
    assert words(bound_on(lab, slide)["List"]) == "", "the new layout's list is there to fill in"
