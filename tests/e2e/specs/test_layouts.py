"""Slides follow layouts: the steps of ``claudiaoffice-log/specs/creates/layouts.feature`` (E10.5).

What a person does is done in the browser: the layout chip in the tool bar, the + that adds a slide. The layouts a
presentation has, its slides and what they hold are put there over the wire as the person's own second connection
(``layout_lab.Lab``), and read back the same way, in slide units.

Scenarios whose steps have no code yet skip and say which step: the offer on a slide, its preview and the strip come
with the next slices of E10.5.
"""

from __future__ import annotations

from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import Person, World, eventually
from layout_lab import PLACES, SLIDE_TABS, Lab, quoted
from pytest_bdd import given, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/creates/layouts.feature")

CHIP = "[data-testid=layout-picker]"
#: axe-core, as the web's own accessibility check loads it (``web/e2e/grid-a11y.cjs``).
AXE = Path(__file__).resolve().parents[3] / "web" / "node_modules" / "axe-core" / "axe.min.js"


def axe_violations(person: Person, selector: str) -> list[str]:
    """What axe-core finds wrong under ``selector`` on the page (BITV, WCAG 2.1 AA): one line per rule and element."""
    page = person.page
    if not page.evaluate("typeof window.axe === 'object'"):  # evaluated, not a script tag: the page's CSP allows none
        page.evaluate("(source) => { (0, eval)(source) }", AXE.read_text(encoding="utf-8"))
    assert page.evaluate("window.axe?.version"), "axe-core did not load"
    found = page.evaluate(
        """async (selector) => {
          const result = await window.axe.run(selector, { runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] })
          return result.violations.flatMap((v) => v.nodes.map((n) => `${v.id}: ${n.target.join(' ')}`))
        }""",
        selector,
    )
    return list(found)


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


# -- the offer -----------------------------------------------------------------------------------------------------
OFFER = "[data-testid=layout-offer]"


def drawn(person: Person, object_id: str):
    return person.page.locator(f'.objects .obj[data-id="{object_id}"]')


def select(person: Person, object_id: str) -> None:
    drawn(person, object_id).click()

    def check() -> None:
        assert "selected" in (drawn(person, object_id).get_attribute("class") or "").split(), "not selected yet"

    eventually(check)


def offered(person: Person) -> list[str]:
    return [b.strip() for b in person.page.locator(f"{OFFER} button").all_inner_texts()]


def left_list(lab: Lab, slide: str) -> dict:
    return bound_on(lab, slide)["Left list"]


def move_left_list(lab: Lab, slide_number: int) -> None:
    """Show slide ``slide_number`` and move its left list to the right with the arrow key (D1533 makes it an offer)."""
    slide = lab.slides()[slide_number - 1]
    box = left_list(lab, slide)["id"]
    lab.show_in_page(slide_number)
    select(lab.ann, box)
    lab.ann.page.keyboard.press("ArrowRight")
    lab.remembered.update(slide=slide, box=box)
    eventually(lambda: _same(frame_of(lab.slide_objects(slide)[box])[0] > PLACES["Left list"][0], True))


@given(quoted('three slides on the layout "{name:Q}"'))
def _three_slides(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=3)


@given(quoted('three slides on "{name:Q}", and I moved the left list on the second slide'))
def _three_and_moved(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=3)
    move_left_list(lab, 2)
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 1))


@given(quoted('one slide on "{name:Q}", and I moved the left list on it'))
def _one_and_moved(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=1)
    move_left_list(lab, 1)
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 1))


@when("I move the left list on the second slide")
def _move_second(lab: Lab) -> None:
    move_left_list(lab, 2)


@then(quoted('the second slide at once follows a new layout named "{name:Q}"'))
def _follows_new(lab: Lab, name: str) -> None:
    slide = lab.slides()[1]
    eventually(lambda: _same(_name(lab, slide), name))
    eventually(lambda: _same(chip(lab.ann), name))


def _name(lab: Lab, slide: str) -> str:
    layout = lab.wire.ok("slide", slide=slide)["layout"]
    return next(entry["name"] for entry in lab.listed() if entry["id"] == layout)


@then(quoted('I am offered "{first:Q}", "{second:Q}" and "{third:Q}"'))
def _offered_three(lab: Lab, first: str, second: str, third: str) -> None:
    eventually(lambda: _same(offered(lab.ann), [first, second, third]))


@then("the first and the third slide have not changed")
def _others_unchanged(lab: Lab) -> None:
    first, _, third = lab.slides()
    for slide in (first, third):
        _same(frame_of(left_list(lab, slide)), PLACES["Left list"])
        _same(lab.wire.ok("slide", slide=slide)["layout"], lab.layouts["Two lists"])


@when(quoted('I choose "{button:Q}"'))
def _choose_button(lab: Lab, button: str) -> None:
    lab.ann.page.locator(f"{OFFER} button", has_text=button).click()


@then("the layout changes at once, without a preview")
def _changed_at_once(lab: Lab) -> None:
    slide = lab.remembered["slide"]
    eventually(lambda: _same(lab.wire.ok("slide", slide=slide)["layout"], lab.layouts["Two lists"]))
    placeholder = next(o for o in lab.layout_objects("Two lists").values() if o["anchor"].get("purpose") == "Left list")
    _same(frame_of(placeholder), frame_of(left_list(lab, slide)))
    assert frame_of(placeholder)[0] > PLACES["Left list"][0], "the layout's left list moved"
    assert lab.ann.page.locator("[role=dialog]").count() == 0, "no preview"
    assert [entry["name"] for entry in lab.listed()] == ["Basic", "Two lists"]


@when(quoted('I choose "New layout from this slide" and name it "{name:Q}"'))
def _new_from_slide(lab: Lab, name: str) -> None:
    lab.ann.page.locator(f"{OFFER} button", has_text="New layout from this slide").click()
    lab.ann.page.fill("[data-testid=new-layout-name]", name)


@then("I am asked what the layout is for, and I answer")
def _answer_purpose(lab: Lab) -> None:
    lab.ann.page.fill("[data-testid=new-layout-purpose]", "One wide list")
    lab.ann.page.click("[data-testid=new-layout-make]")


@then(quoted('the second slide follows "{name:Q}" and the other two still follow "{old:Q}" unchanged'))
def _second_follows_named(lab: Lab, name: str, old: str) -> None:
    first, second, third = lab.slides()
    eventually(lambda: _same(_name(lab, second), name))
    for slide in (first, third):
        _same(_name(lab, slide), old)
        _same(frame_of(left_list(lab, slide)), PLACES["Left list"])
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 0))


@then(quoted('"{name:Q}" is among the layouts I can choose for any slide'))
def _among_choices(lab: Lab, name: str) -> None:
    lab.ann.page.locator(CHIP).click()
    names = lab.ann.page.locator("[role=listbox] [data-layout] .label").all_inner_texts()
    lab.ann.page.keyboard.press("Escape")
    assert name in names, names


@then(
    quoted('the left list is where it was, the second slide follows "{name:Q}" again and no layout "{gone:Q}" is left')
)
def _taken_back(lab: Lab, name: str, gone: str) -> None:
    slide = lab.remembered["slide"]
    eventually(lambda: _same(_name(lab, slide), name))
    _same(frame_of(left_list(lab, slide)), PLACES["Left list"])
    assert gone not in [entry["name"] for entry in lab.listed()]
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 0))


@given(quoted('a slide on "{name:Q}" with a text box I added'))
def _slide_with_own_box(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=1)
    x, y, w, h = FREE
    lab.remembered["free"] = lab.wire.ok("add_object", slide=lab.slides()[0], kind="text", x=x, y=y, w=w, h=h)["object"]
    lab.show_in_page(1)


@when("I move, resize and delete that box")
def _move_resize_delete(lab: Lab) -> None:
    box = lab.remembered["free"]
    select(lab.ann, box)
    lab.ann.page.keyboard.press("ArrowLeft")
    eventually(lambda: _same(frame_of(lab.slide_objects(lab.slides()[0])[box])[0] < FREE[0], True))
    x, y, w, h = frame_of(lab.slide_objects(lab.slides()[0])[box])
    lab.wire.ok("resize_object", id=box, x=x, y=y, w=w + 40, h=h)  # dragging the handles is the E10.27 specs' part
    lab.ann.page.keyboard.press("Delete")
    eventually(lambda: _same(box in lab.slide_objects(lab.slides()[0]), False))


@then("I am not offered anything")
def _nothing_offered(lab: Lab) -> None:
    _same(lab.ann.page.locator(OFFER).count(), 0)
    _same(_name(lab, lab.slides()[0]), "Two lists")


@given(quoted('a slide on "{name:Q}" with the left list selected'))
def _left_selected(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=1)
    lab.show_in_page(1)
    lab.remembered["box"] = left_list(lab, lab.slides()[0])["id"]
    select(lab.ann, lab.remembered["box"])


@when("I type into it and make a word bold")
def _type_and_bold(lab: Lab) -> None:
    page = lab.ann.page
    page.keyboard.press("Enter")  # write in it
    page.keyboard.type("Revenue up")
    page.keyboard.press("Control+Shift+ArrowLeft")
    page.keyboard.press("Control+b")
    page.keyboard.press("Enter")
    eventually(lambda: _same(words(lab.slide_objects(lab.slides()[0])[lab.remembered["box"]]), "Revenue up"))


@then("I am not offered to update the layout")
def _not_offered_update(lab: Lab) -> None:
    _nothing_offered(lab)


# -- the preview ---------------------------------------------------------------------------------------------------
PREVIEW = "[data-testid=update-preview]"


@then("I see all three slides before and after, with the changed box outlined")
def _see_before_after(lab: Lab) -> None:
    page = lab.ann.page
    eventually(lambda: _same(page.locator(f"{PREVIEW} .grid .slide").count(), 3))
    _same(page.locator(f"{PREVIEW} [data-testid=preview-outline]").count(), 2)  # the two other slides' left lists
    page.click("[data-testid=preview-before]")
    _same(page.locator(f"{PREVIEW} [data-testid=preview-outline]").count(), 0)
    page.click("[data-testid=preview-after]")
    lab.remembered["moved"] = frame_of(lab.slide_objects(lab.remembered["slide"])[lab.remembered["box"]])


@then("when I confirm, all three slides show the left list where I put it")
def _confirm_all(lab: Lab) -> None:
    lab.ann.page.click("[data-testid=preview-update]")
    want = lab.remembered["moved"]
    eventually(lambda: _same({frame_of(left_list(lab, slide)) for slide in lab.slides()}, {want}))


@then(quoted('no layout "{name:Q}" is left'))
def _none_left(lab: Lab, name: str) -> None:
    eventually(lambda: _same(name in [entry["name"] for entry in lab.listed()], False))
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 0))


@given(
    quoted(
        'three slides on "{name:Q}": the first has text in the left list, the second is the one I delete it on, the'
        " third has an empty left list"
    )
)
def _three_for_delete(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=3)
    first, _, third = lab.slides()
    lab.wire.ok("set_text", id=left_list(lab, first)["id"], text="Revenue up 12 %")
    lab.remembered.update(first_left=left_list(lab, first)["id"], third_left=left_list(lab, third)["id"])


@when(quoted('I delete the left list on the second slide and choose "{button:Q}"'))
def _delete_and_update(lab: Lab, button: str) -> None:
    second = lab.slides()[1]
    box = left_list(lab, second)["id"]
    lab.show_in_page(2)
    select(lab.ann, box)
    lab.ann.page.keyboard.press("Delete")
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 1))
    lab.ann.page.locator(f"{OFFER} button", has_text=button).click()


@then("the preview says that one slide keeps its text as a free box and that one empty box is removed")
def _preview_says(lab: Lab) -> None:
    said = lab.ann.page.locator("[data-testid=preview-said]")
    eventually(lambda: _says(said.inner_text(), "1 slide keeps its text as a free box"))
    _says(said.inner_text(), "1 empty box is removed")


def _says(text: str, words: str) -> None:
    assert words in text, f"{words!r} is not in {text!r}"


@then("when I confirm, the first slide keeps its text as a free box where it was and the third has no left list")
def _confirm_delete(lab: Lab) -> None:
    lab.ann.page.click("[data-testid=preview-update]")
    first, _, third = lab.slides()

    def done() -> None:
        kept = lab.slide_objects(first)[lab.remembered["first_left"]]
        assert not kept["anchor"].get("bound_to_placeholder"), "free"
        _same(frame_of(kept), PLACES["Left list"])
        _same(lab.remembered["third_left"] in lab.slide_objects(third), False)

    eventually(done)


@then("I can reach and choose every button of the offer with the keyboard")
def _offer_by_keyboard(lab: Lab) -> None:
    page = lab.ann.page
    buttons = page.locator(f"{OFFER} button")
    for i in range(buttons.count()):
        buttons.nth(i).focus()
        _same(page.evaluate("document.activeElement?.closest('[data-testid=layout-offer]') !== null"), True)
    _same(axe_violations(lab.ann, OFFER), [])
    buttons.first.focus()
    page.keyboard.press("Enter")  # Update layout · 3 slides instead: the preview opens
    eventually(lambda: _same(page.locator(PREVIEW).count(), 1))
    _same(axe_violations(lab.ann, ".modal"), [])


@then('the preview has "Show as list", which says for each slide what changes in words')
def _preview_as_list(lab: Lab) -> None:
    page = lab.ann.page
    page.click("[data-testid=preview-as-list]")
    items = page.locator("[data-testid=preview-list] li").all_inner_texts()
    _same(axe_violations(lab.ann, ".modal"), [])
    _same(len(items), 3)
    assert any("1 box moves or changes" in item for item in items), items
    assert any("the slide you changed" in item for item in items), items
    page.keyboard.press("Escape")
    eventually(lambda: _same(page.locator(PREVIEW).count(), 0))
    _same(_name(lab, lab.remembered["slide"]), "Two lists 2")  # Cancel changed nothing


# -- other objects of the layout -----------------------------------------------------------------------------------
UPDATE_THREE = "Update layout · 3 slides instead"


def logo_on(lab: Lab, slide: str) -> dict | None:
    """The logo the layout of ``slide`` draws on it: the layout's own, or its copy on a provisional layout."""
    logo = lab.remembered["logo"]
    under = lab.wire.ok("slide", slide=slide)["under"]
    return next((o for o in under if logo in (o["id"], o["anchor"].get("copied_from"))), None)


def on_second_slide(lab: Lab, key: str) -> None:
    """Show the second slide, select the logo there and press ``key``; the slide comes to follow a layout of its own."""
    second = lab.slides()[1]
    lab.show_in_page(2)
    select(lab.ann, lab.remembered["logo"])
    lab.ann.page.keyboard.press(key)
    eventually(lambda: _same(lab.wire.ok("slide", slide=second)["layout"] == lab.layouts["Branded"], False))


@given("a layout with a logo and three slides that follow it")
def _logo_layout(lab: Lab) -> None:
    lab.layout("Branded", "With our logo", slides=3, purposes=("Title",))
    lab.remembered["logo"] = lab.logo("Branded")


@when("I move the logo on the second slide")
def _move_logo(lab: Lab) -> None:
    on_second_slide(lab, "ArrowLeft")
    moved = logo_on(lab, lab.slides()[1])
    assert moved is not None and moved["anchor"]["x"] < 1400, moved
    lab.remembered["moved"] = (moved["anchor"]["x"], moved["anchor"]["y"])
    first, _, third = lab.slides()
    for slide in (first, third):
        _same(logo_on(lab, slide)["anchor"]["x"], 1400)


@when("I delete the logo on the second slide")
def _delete_logo(lab: Lab) -> None:
    on_second_slide(lab, "Delete")
    _same(logo_on(lab, lab.slides()[1]), None)


@then(quoted('I am offered "{first:Q}" and "{second:Q}"'))
def _offered_two(lab: Lab, first: str, second: str) -> None:
    eventually(lambda: _same(offered(lab.ann)[:2], [first, second]))


@then("I am offered to update the layout for all three slides or to make a new layout")
def _offered_update_or_new(lab: Lab) -> None:
    eventually(lambda: _same(offered(lab.ann)[:2], [UPDATE_THREE, "New layout from this slide"]))


@then("when I update, the logo is in the new place on all three slides")
def _update_logo(lab: Lab) -> None:
    page = lab.ann.page
    page.locator(f"{OFFER} button", has_text=UPDATE_THREE).click()
    eventually(lambda: _same(page.locator(f"{PREVIEW} [data-testid=preview-outline]").count(), 2))
    page.click("[data-testid=preview-update]")
    want = lab.remembered["moved"]

    def everywhere() -> None:
        _same({(o["anchor"]["x"], o["anchor"]["y"]) for o in (logo_on(lab, s) for s in lab.slides())}, {want})
        _same({lab.wire.ok("slide", slide=s)["layout"] for s in lab.slides()}, {lab.layouts["Branded"]})

    eventually(everywhere)


@given(quoted('a layout with the footer "{text:Q}" and three slides that follow it'))
def _footer_layout(lab: Lab, text: str) -> None:
    layout = lab.layout("Branded", "With our footer", slides=3, purposes=("Title",))
    footer = lab.wire.ok("add_object", slide=layout, kind="text", x=80, y=820, w=600, h=50, text=text)["object"]
    lab.remembered.update(footer=footer, footer_text=text)


def footer_on(lab: Lab, slide: str) -> dict:
    """The footer the layout of ``slide`` draws on it: the layout's own, or its copy on a provisional layout."""
    footer = lab.remembered["footer"]
    under = lab.wire.ok("slide", slide=slide)["under"]
    return next(o for o in under if footer in (o["id"], o["anchor"].get("copied_from")))


@when(quoted('I change the footer on the second slide to "{text:Q}" and keep typing'))
def _type_footer(lab: Lab, text: str) -> None:
    page = lab.ann.page
    lab.show_in_page(2)
    drawn(lab.ann, lab.remembered["footer"]).dblclick()
    page.keyboard.press("Control+a")
    page.keyboard.type(text)
    lab.remembered["typed"] = text


@then("I am offered nothing while I am in the box")
def _nothing_while_typing(lab: Lab) -> None:
    lab.ann.page.keyboard.type(" ")
    lab.ann.page.keyboard.press("Backspace")
    _same(lab.ann.page.locator(OFFER).count(), 0)
    second = lab.slides()[1]
    _same(lab.wire.ok("slide", slide=second)["layout"], lab.layouts["Branded"])
    _same(words(footer_on(lab, second)), lab.remembered["footer_text"])


@then(quoted('when I leave the box I am offered "{first:Q}" and "{second:Q}"'))
def _offered_on_leaving(lab: Lab, first: str, second: str) -> None:
    slide = lab.ann.page.locator("[data-testid=slide]")
    box = slide.bounding_box()
    slide.click(position={"x": box["width"] * 0.5, "y": box["height"] * 0.55})  # beside every box
    eventually(lambda: _same(offered(lab.ann)[:2], [first, second]))
    first_slide, second_slide, third = lab.slides()
    _same(words(footer_on(lab, second_slide)), lab.remembered["typed"])
    for other in (first_slide, third):
        _same(words(footer_on(lab, other)), lab.remembered["footer_text"])


# -- naming and tidiness -------------------------------------------------------------------------------------------
def held_on(lab: Lab, slide: str) -> dict[str, tuple]:
    """What a slide holds, by id: each box's frame and words."""
    return {key: (frame_of(o), words(o)) for key, o in lab.slide_objects(slide).items()}


@given(quoted('a slide on the provisional layout "{name:Q}" that I never named'))
def _on_provisional(lab: Lab, name: str) -> None:
    lab.layout("Two lists", "Compare two things", slides=3)
    second = lab.slides()[1]
    lab.wire.ok("set_text", id=left_list(lab, second)["id"], text="Revenue up 12 %")
    move_left_list(lab, 2)
    eventually(lambda: _same(_name(lab, second), name))
    lab.remembered.update(provisional=lab.wire.ok("slide", slide=second)["layout"], held=held_on(lab, second))


@when("I choose another layout for the slide")
def _choose_another(lab: Lab) -> None:
    choose_layout(lab.ann, "basic")
    eventually(lambda: _same(lab.wire.ok("slide", slide=lab.remembered["slide"])["layout"], "basic"))


@then(quoted('"{name:Q}" is no longer in the list of layouts'))
def _no_longer_listed(lab: Lab, name: str) -> None:
    eventually(lambda: _same(name in [entry["name"] for entry in lab.listed()], False))
    page = lab.ann.page
    page.locator(CHIP).click()
    options = page.locator("[role=listbox] [data-layout]")
    eventually(lambda: _same(options.count() > 0, True))
    assert not any(name in text for text in options.all_inner_texts()), options.all_inner_texts()
    _same(axe_violations(lab.ann, CHIP), [])
    _same(axe_violations(lab.ann, "[role=listbox]"), [])  # the list the chip opens
    options.first.focus()  # the arrows walk the list (a listbox, BITV 4.1.2)
    page.keyboard.press("End")
    _same(page.evaluate("document.activeElement?.dataset.layout"), options.last.get_attribute("data-layout"))
    page.keyboard.press("ArrowUp")
    _same(
        page.evaluate("document.activeElement?.dataset.layout"),
        options.nth(options.count() - 2).get_attribute("data-layout"),
    )
    page.keyboard.press("Escape")


@then(quoted('when I undo, the slide is on "{name:Q}" again, with everything on it'))
def _undo_brings_back(lab: Lab, name: str) -> None:
    page = lab.ann.page
    page.locator("[data-testid=slide]").click(position={"x": 5, "y": 5})  # the slide has the keys
    page.keyboard.press("Control+z")
    slide = lab.remembered["slide"]
    eventually(lambda: _same(_name(lab, slide), name))
    _same(held_on(lab, slide), lab.remembered["held"])
    eventually(lambda: _same(chip(lab.ann), name))


@given(quoted('a slide on the provisional layout "{name:Q}" that I never named, and no other slide follows it'))
def _alone_on_provisional(lab: Lab, name: str) -> None:
    _on_provisional(lab, name)  # the second of three slides; the others follow "Two lists"


@when("I delete the slide")
def _delete_slide(lab: Lab) -> None:
    page = lab.ann.page
    slide = lab.remembered["slide"]
    page.locator(f'{SLIDE_TABS}[data-thing="{slide}"]').focus()
    page.keyboard.press("Delete")
    eventually(lambda: _same(slide in lab.slides(), False))
    eventually(lambda: _same(page.locator(SLIDE_TABS).count(), 2))


# -- two people ----------------------------------------------------------------------------------------------------
@given(quoted('a colleague and I have the same presentation open, with three slides on "{name:Q}"'))
def _with_colleague(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=3)
    ben = lab.world.join("Ben")
    lab.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    lab.remembered["ben"] = ben


@when(quoted('I update "{name:Q}" for all slides while my colleague adds a fourth slide on "{same:Q}"'))
def _update_while_adding(lab: Lab, name: str, same: str) -> None:
    ben = lab.remembered["ben"]
    move_left_list(lab, 2)
    page = lab.ann.page
    page.locator(f"{OFFER} button", has_text="Update layout · 3 slides instead").click()
    eventually(lambda: _same(page.locator(PREVIEW).count(), 1))  # the preview reaches three slides
    ben.page.locator(SLIDE_TABS).nth(2).click()  # the third slide, on "Two lists": the new one follows it
    ben.page.locator("[aria-label=slides] .add").click()
    eventually(lambda: _same(len(lab.slides()), 4))
    _same(lab.wire.ok("slide", slide=lab.slides()[3])["layout"], lab.layouts[same])
    lab.remembered["moved"] = frame_of(lab.slide_objects(lab.remembered["slide"])[lab.remembered["box"]])
    page.click("[data-testid=preview-update]")


@then("all four slides show the left list in the new place")
def _four_moved(lab: Lab) -> None:
    want = lab.remembered["moved"]
    eventually(lambda: _same([frame_of(left_list(lab, slide)) for slide in lab.slides()], [want] * 4))
    ben = lab.remembered["ben"]
    eventually(lambda: _same(ben.page.locator(SLIDE_TABS).count(), 4))  # my colleague sees the four as well
    eventually(lambda: _same(lab.ann.page.locator(OFFER).count(), 0))
