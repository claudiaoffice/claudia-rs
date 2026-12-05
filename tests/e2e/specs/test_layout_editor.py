"""The layout editor: the steps of ``claudiaoffice-log/specs/creates/layout-editor.feature`` (E10.27, D1542-D1547).

What a person does is done in the browser: Format ▸ Layout ▸ Edit This Layout… and New Layout…, the band, the strip of
layouts, the panel, the canvas and the context menu. The setup of a scenario (the layouts a presentation has, its
slides and what they hold) is put there over the wire as the person's own second connection, since only E10.5 will let
a person choose a slide's layout in the page; where an object is and what a slide holds is read back the same way, in
slide units, as any client reads it.

Scenarios whose steps have no code yet skip and say which step: those that need a slide number on a layout (there is
no such object yet), a keyboard and screen reader walk, an export, or a second person typing while the layout moves.
"""

from __future__ import annotations

import contextlib
import io
import re
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import PASSWORD, Person, World, eventually
from live import Session
from parse import with_pattern
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE_TYPE
from pytest_bdd import given, parsers, scenarios, then, when
from websockets.sync.client import connect

scenarios("../../../claudiaoffice-log/specs/creates/layout-editor.feature")


@with_pattern(r'[^"]+')
def _between_quotes(text: str) -> str:
    return text


def quoted(step: str):
    """A step whose ``"{name:Q}"`` takes what lies between two quotes and no quote, so that a short step ("a slide on
    "Two lists"") does not also match a longer one that begins the same way."""
    return parsers.parse(step, extra_types={"Q": _between_quotes})


BAND = "[data-testid=layout-band]"
STRIP = "[data-testid=layout-strip]"
SLIDE_TABS = "[aria-label=slides] [role=tab]"
#: Where the placeholders of "Two lists" lie, in slide units: (x, y, w, h).
PLACES = {"Title": (80, 40, 1440, 140), "Left list": (80, 220, 700, 560), "Right list": (820, 220, 700, 560)}
#: A small GIF, 4 by 2 pixels: the logo.
LOGO = "R0lGODlhBAACAIAAAP8AAAAAACH5BAAAAAAALAAAAAAEAAIAAAIDhI8FADs="


class Lab:
    """Ann's presentation, open in her browser, and her second connection to it, over which the scenario is set up and
    read back."""

    def __init__(self, world: World):
        self.world = world
        self.ann = world.join("Ann", "creates")
        self.ann.create()
        self._stack = contextlib.ExitStack()
        url = f"{world.url.replace('http', 'ws', 1)}/api/creates/docs/{self.ann.document}/ws"
        self.wire = Session(self._stack.enter_context(connect(url, open_timeout=30)))
        self.wire.hello(user="ann", password=PASSWORD)
        self.layouts: dict[str, str] = {}  # by name
        self.placeholders: dict[str, str] = {}  # of the layout being set up, by purpose
        self.remembered: dict = {}

    def close(self) -> None:
        self._stack.close()

    # -- setting up
    def slides(self) -> list[str]:
        return [slide["id"] for slide in self.wire.ok("slides")]

    def layout(self, name: str, purpose: str = "", slides: int = 0, purposes=("Title", "Left list", "Right list")):
        """A layout of the presentation; ``slides`` slides follow it (the first ones, made if there are too few), and
        then its placeholders are added, so that each of those slides gets its boxes (D1544)."""
        layout = self.wire.ok("new_layout", copy_of="basic", name=name, purpose=purpose)["layout"]
        self.layouts[name] = layout
        while len(self.slides()) < slides:
            self.wire.ok("add_slide")
        for slide in self.slides()[:slides]:
            self.wire.ok("set_slide_layout", slide=slide, layout=layout)
        for purpose_of in purposes:
            self.placeholder(name, purpose_of)
        return layout

    def placeholder(self, layout: str, purpose: str, kind: str = "text") -> str:
        x, y, w, h = PLACES.get(purpose, (300, 300, 400, 200))
        made = self.wire.ok(
            "add_placeholder", layout=self.layouts[layout], kind=kind, purpose=purpose, x=x, y=y, w=w, h=h
        )
        self.placeholders[purpose] = made["object"]
        return made["object"]

    def logo(self, layout: str) -> str:
        made = self.wire.ok(
            "add_image",
            slide=self.layouts[layout],
            x=1400,
            y=780,
            w=160,
            h=80,
            data=LOGO,
            alt="logo",
            source_name="logo.gif",
        )
        return made["object"]

    def show_in_page(self, slide: int = 1) -> None:
        """Open the presentation again, as it is now, on slide ``slide``."""
        self.ann.reopen()
        self.ann.wait_until_open()
        self.ann.page.locator(SLIDE_TABS).nth(slide - 1).click()

    # -- reading back
    def layout_objects(self, layout: str) -> dict[str, dict]:
        return {o["id"]: o for o in self.wire.ok("layout", layout=self.layouts.get(layout, layout))["objects"]}

    def purposes(self, layout: str) -> set[str]:
        return {o["anchor"].get("purpose") for o in self.layout_objects(layout).values()} - {None}

    def boxes(self, placeholder: str) -> dict[str, dict]:
        """What each slide holds in the place of ``placeholder``, by slide."""
        return {
            slide: o
            for slide in self.slides()
            for o in self.wire.ok("slide", slide=slide)["objects"]
            if o["anchor"].get("bound_to_placeholder") == placeholder
        }

    def slide_objects(self, slide: str) -> dict[str, dict]:
        return {o["id"]: o for o in self.wire.ok("slide", slide=slide)["objects"]}

    def listed(self) -> list[dict]:
        return self.wire.ok("layouts")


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


def edit_layout(person: Person) -> None:
    person.menu("Format", "Layout", "Edit This Layout…")


def new_layout(person: Person) -> None:
    person.menu("Format", "Layout", "New Layout…")


def band(person: Person) -> str:
    return person.page.locator(BAND).inner_text()


def chosen_layout(person: Person) -> str:
    return person.page.locator(f"{STRIP} [role=tab][aria-selected=true]").inner_text().strip()


def drawn(person: Person, object_id: str):
    return person.page.locator(f'.objects .obj[data-id="{object_id}"]')


def select(person: Person, object_id: str) -> None:
    drawn(person, object_id).click()

    def check() -> None:
        assert "selected" in (drawn(person, object_id).get_attribute("class") or "").split(), "not selected yet"

    eventually(check)


def move_right(person: Person, object_id: str) -> None:
    """Select an object and move it to the right with the arrow key (a step of the grid, or of 10 units)."""
    select(person, object_id)
    person.page.keyboard.press("ArrowRight")


def is_editing(person: Person, name: str) -> None:
    eventually(lambda: _says(band(person), f"Editing layout “{name}”"))


def _says(text: str, words: str) -> None:
    assert words in text, f"{words!r} is not in {text!r}"


# -- opening and leaving -------------------------------------------------------------------------------------------


@given(quoted('a presentation with {count:d} slides on the layout "{name:Q}", and I am on the fifth'))
def _twelve(lab: Lab, count: int, name: str) -> None:
    lab.layout(name, "Compare two things", slides=count)
    lab.show_in_page(5)
    lab.remembered["from"] = lab.slides()[4]


@when("I choose Format ▸ Layout ▸ Edit this layout…")
def _choose_edit(lab: Lab) -> None:
    edit_layout(lab.ann)


@then(quoted('I see the layout "{name:Q}" on the canvas, with the same tools as on a slide'))
def _on_canvas(lab: Lab, name: str) -> None:
    page = lab.ann.page
    eventually(lambda: _same(page.locator("[data-testid=slide]").get_attribute("data-slide"), lab.layouts[name]))
    for placeholder in lab.placeholders.values():
        assert drawn(lab.ann, placeholder).count() == 1
    assert page.locator('[data-tool="text"]').is_visible()


def _same(got, want) -> None:
    assert got == want, f"{got!r} is not {want!r}"


@then(quoted('a band says "{said:Q}" with a button "Done"'))
def _band_says(lab: Lab, said: str) -> None:
    editing, _, rest = said.partition(" · ")
    text = band(lab.ann)
    _says(text, editing)
    _says(text, rest)
    assert lab.ann.page.locator("[data-testid=layout-done]").inner_text().strip() == "Done"


@then(quoted('the strip on the left shows the layouts instead of the slides, with "{name:Q}" chosen'))
def _strip_shows_layouts(lab: Lab, name: str) -> None:
    page = lab.ann.page
    assert page.locator(SLIDE_TABS).count() == 0
    assert chosen_layout(lab.ann) == name


@then(quoted('under the band the field "What is it for?" says "{purpose:Q}"'))
def _purpose_field(lab: Lab, purpose: str) -> None:
    assert lab.ann.page.locator("[data-testid=layout-purpose]").input_value() == purpose


@given(quoted('I opened the layout "{name:Q}" from the fifth slide'))
def _opened_from_fifth(lab: Lab, name: str) -> None:
    _twelve(lab, 12, name)
    edit_layout(lab.ann)
    is_editing(lab.ann, name)


@when('I choose "Done"')
def _done(lab: Lab) -> None:
    lab.ann.page.click("[data-testid=layout-done]")


@when("I press Escape")
def _escape(lab: Lab) -> None:
    lab.ann.page.keyboard.press("Escape")


@then("I am back on the fifth slide, and the strip shows the slides again")
def _back_on_fifth(lab: Lab) -> None:
    page = lab.ann.page
    eventually(lambda: _same(page.locator(BAND).count(), 0))
    assert page.locator("[data-testid=slide]").get_attribute("data-slide") == lab.remembered["from"]
    assert page.locator(f"{SLIDE_TABS}[aria-selected=true]").inner_text().strip().startswith("Slide 5")


@given(quoted('I am editing the layout "{name:Q}"'))
def _editing(lab: Lab, name: str) -> None:
    lab.layout(name, "Compare two things", slides=1)
    lab.layout("Title and content", purposes=("Title",), slides=0)
    lab.show_in_page()
    edit_layout(lab.ann)
    is_editing(lab.ann, name)


@when(quoted('I choose "{name:Q}" in the strip'))
def _choose_in_strip(lab: Lab, name: str) -> None:
    lab.ann.page.locator(f"{STRIP} [role=tab]", has_text=re.compile("^" + re.escape(name))).click()


@then(quoted('I am editing "{name:Q}", and the band says how many slides follow it'))
def _editing_that(lab: Lab, name: str) -> None:
    is_editing(lab.ann, name)
    follow = next(layout["slides"] for layout in lab.listed() if layout["name"] == name)
    _says(band(lab.ann), "No slide follows it yet" if follow == 0 else f"{follow} slide")
    assert chosen_layout(lab.ann) == name


# -- changes apply to every slide at once ------------------------------------------------------------------------


@given(quoted('three slides on "{name:Q}", the first with text in its left list'))
def _three_with_text(lab: Lab, name: str) -> None:
    lab.layout(name, slides=3)
    first = lab.boxes(lab.placeholders["Left list"])[lab.slides()[0]]
    lab.wire.ok("set_text", id=first["id"], text="Apples and pears")
    lab.remembered["text box"] = first["id"]
    lab.show_in_page()


@given(quoted('three slides on "{name:Q}"'))
def _three(lab: Lab, name: str) -> None:
    lab.layout(name, slides=3)
    lab.show_in_page()


@when(quoted('I edit the layout "{name:Q}" and move the placeholder "{purpose:Q}"'))
def _edit_and_move(lab: Lab, name: str, purpose: str) -> None:
    edit_layout(lab.ann)
    is_editing(lab.ann, name)
    lab.remembered["notices"] = len(lab.ann.notices())
    placeholder = lab.placeholders[purpose]
    move_right(lab.ann, placeholder)

    def moved() -> None:
        now = lab.layout_objects(name)[placeholder]["anchor"]["x"]
        assert now > PLACES[purpose][0], f"still at {now}"
        lab.remembered["x"] = now

    eventually(moved)


@then("I am not offered anything")
def _no_offer(lab: Lab) -> None:
    assert lab.ann.page.locator(".modal").count() == 0
    assert len(lab.ann.notices()) == lab.remembered["notices"]


@then("on all three slides the left list is in the new place, and the first still holds its text")
def _moved_everywhere(lab: Lab) -> None:
    def check() -> None:
        boxes = lab.boxes(lab.placeholders["Left list"])
        assert len(boxes) == 3
        assert {box["anchor"]["x"] for box in boxes.values()} == {lab.remembered["x"]}
        assert boxes[lab.slides()[0]]["paragraph"]["text"] == "Apples and pears"

    eventually(check)


@given(quoted('I am editing "{name:Q}", which three slides follow, and I moved the placeholder "{purpose:Q}"'))
def _moved(lab: Lab, name: str, purpose: str) -> None:
    _three(lab, name)
    _edit_and_move(lab, name, purpose)


@when("I choose Edit ▸ Undo once")
def _undo(lab: Lab) -> None:
    lab.ann.menu("Edit", "Undo")


@then("the left list is back in its old place on the layout and on all three slides")
def _back_in_place(lab: Lab) -> None:
    placeholder = lab.placeholders["Left list"]

    def check() -> None:
        assert lab.layout_objects("Two lists")[placeholder]["anchor"]["x"] == PLACES["Left list"][0]
        boxes = lab.boxes(placeholder)
        assert len(boxes) == 3 and {box["anchor"]["x"] for box in boxes.values()} == {PLACES["Left list"][0]}

    eventually(check)


# -- adding and removing placeholders ----------------------------------------------------------------------------


@when(quoted('I edit the layout and choose "Add placeholder" ▸ "{kind:Q}" in the panel'))
def _add_placeholder(lab: Lab, kind: str) -> None:
    edit_layout(lab.ann)
    is_editing(lab.ann, "Two lists")
    lab.remembered["before"] = set(lab.layout_objects("Two lists"))
    lab.ann.page.click(f"[data-testid=add-placeholder-{kind.lower()}]")

    def added() -> None:
        new = set(lab.layout_objects("Two lists")) - lab.remembered["before"]
        assert len(new) == 1
        lab.remembered["new"] = new.pop()

    eventually(added)


@then(quoted("the layout has a new {kind} placeholder with a purpose label of its own"))
def _new_placeholder(lab: Lab, kind: str) -> None:
    made = lab.layout_objects("Two lists")[lab.remembered["new"]]
    assert made["kind"] == ("image" if kind == "Picture" else "text")
    purpose = made["anchor"]["purpose"]
    assert purpose and purpose not in PLACES
    eventually(lambda: _says(drawn(lab.ann, made["id"]).locator(".purpose").inner_text(), purpose))


@then("each of the three slides has an empty box in that place, which shows nothing in the slide show")
def _empty_boxes(lab: Lab) -> None:
    made = lab.layout_objects("Two lists")[lab.remembered["new"]]

    def check() -> None:
        boxes = lab.boxes(made["id"])
        assert len(boxes) == 3
        for box in boxes.values():
            assert (box["anchor"]["x"], box["anchor"]["y"]) == (made["anchor"]["x"], made["anchor"]["y"])
            assert box["ref"] is None if box["kind"] == "image" else box["paragraph"]["text"] == ""

    eventually(check)
    page = lab.ann.page
    page.click("[data-testid=layout-done]")
    page.click('[data-tool="present"]')
    shown = page.locator("[data-testid=show-slide]").first
    shown.wait_for()
    assert shown.inner_text().strip() == ""
    assert shown.locator("img").count() == 0
    end_show(page)
    edit_layout(lab.ann)
    is_editing(lab.ann, "Two lists")


@then("one undo takes the placeholder and the three boxes away")
def _undo_takes_it_away(lab: Lab) -> None:
    new = lab.remembered["new"]
    lab.ann.menu("Edit", "Undo")
    eventually(lambda: _same((new in lab.layout_objects("Two lists"), lab.boxes(new)), (False, {})))


@given(
    quoted('three slides on "{name:Q}": the first has text in its right list, the other two have an empty right list')
)
def _right_list_text(lab: Lab, name: str) -> None:
    lab.layout(name, slides=3)
    first = lab.boxes(lab.placeholders["Right list"])[lab.slides()[0]]
    lab.wire.ok("set_text", id=first["id"], text="Pears")
    lab.remembered["kept"] = first["id"]
    lab.show_in_page()


@when(quoted('I edit the layout and delete the placeholder "{purpose:Q}"'))
def _delete_placeholder(lab: Lab, purpose: str) -> None:
    edit_layout(lab.ann)
    is_editing(lab.ann, "Two lists")
    select(lab.ann, lab.placeholders[purpose])
    lab.ann.page.keyboard.press("Delete")
    eventually(lambda: _same(lab.placeholders[purpose] in lab.layout_objects("Two lists"), False))


@then("the first slide keeps its text in a free box where the right list was")
def _kept_free(lab: Lab) -> None:
    kept = lab.slide_objects(lab.slides()[0])[lab.remembered["kept"]]
    assert kept["paragraph"]["text"] == "Pears"
    assert not kept["anchor"].get("bound_to_placeholder")
    assert (kept["anchor"]["x"], kept["anchor"]["y"]) == PLACES["Right list"][:2]


@then("the other two slides have no right list any more")
def _others_without(lab: Lab) -> None:
    for slide in lab.slides()[1:]:
        assert all(o["anchor"]["x"] != PLACES["Right list"][0] for o in lab.slide_objects(slide).values())


@then(quoted('one undo makes "{purpose:Q}" a placeholder again, with all three boxes bound to it'))
def _undo_binds_again(lab: Lab, purpose: str) -> None:
    lab.ann.menu("Edit", "Undo")
    placeholder = lab.placeholders[purpose]

    def check() -> None:
        assert lab.layout_objects("Two lists")[placeholder]["anchor"]["purpose"] == purpose
        assert len(lab.boxes(placeholder)) == 3

    eventually(check)


# -- making a free object a placeholder --------------------------------------------------------------------------


def _pasted_text_box(lab: Lab, name: str, words: str) -> str:
    lab.layout(name, slides=3)
    lab.show_in_page()
    made = lab.wire.ok("add_object", slide=lab.layouts[name], kind="text", x=300, y=820, w=900, h=60)["object"]
    lab.wire.ok("set_text", id=made, text=words)
    edit_layout(lab.ann)
    is_editing(lab.ann, name)
    eventually(lambda: _same(drawn(lab.ann, made).count(), 1))
    lab.remembered["box"] = made
    lab.remembered["frame"] = {k: lab.layout_objects(name)[made][k] for k in ("w", "h", "style")}
    return made


@given(quoted('I am editing "{name:Q}", and I pasted a free text box "{words:Q}" on it'))
def _editing_with_box(lab: Lab, name: str, words: str) -> None:
    _pasted_text_box(lab, name, words)


@given(quoted('I am editing "{name:Q}", and I pasted a free text box on it'))
def _editing_with_a_box(lab: Lab, name: str) -> None:
    _pasted_text_box(lab, name, "A note")


@when('I select the text box and choose "Make placeholder" in the panel')
def _make_placeholder(lab: Lab) -> None:
    select(lab.ann, lab.remembered["box"])
    lab.ann.page.click("[data-testid=make-placeholder]")


@then("the box keeps its frame and its look and is drawn as a placeholder with a purpose label")
def _kept_frame(lab: Lab) -> None:
    box = lab.remembered["box"]

    def check() -> None:
        made = lab.layout_objects("Two lists")[box]
        assert made["anchor"].get("purpose")
        assert {k: made[k] for k in ("w", "h", "style")} == lab.remembered["frame"]
        assert (made["anchor"]["x"], made["anchor"]["y"]) == (300, 820)

    eventually(check)
    eventually(lambda: _same(drawn(lab.ann, box).locator(".purpose").count(), 1))


@then(quoted('a sentence says that "{words:Q}" is its hint now'))
def _sentence(lab: Lab, words: str) -> None:
    eventually(lambda: _says(" | ".join(lab.ann.notices()), f"“{words}” is its hint now."))


@then(quoted('every slide that follows "{name:Q}" has an empty box in that place'))
def _empty_box_everywhere(lab: Lab, name: str) -> None:
    def check() -> None:
        boxes = lab.boxes(lab.remembered["box"])
        assert len(boxes) == 3
        assert all(box["paragraph"]["text"] == "" and box["anchor"]["y"] == 820 for box in boxes.values())

    eventually(check)


@then("one undo makes it a free text box with its words again")
def _undo_free(lab: Lab) -> None:
    lab.ann.menu("Edit", "Undo")
    box = lab.remembered["box"]

    def check() -> None:
        made = lab.layout_objects("Two lists")[box]
        assert not made["anchor"].get("purpose")
        assert made["paragraph"]["text"] == "Please quote the source of the claim"
        assert lab.boxes(box) == {}

    eventually(check)


@when("I open the context menu of the text box")
def _context_menu(lab: Lab) -> None:
    select(lab.ann, lab.remembered["box"])
    drawn(lab.ann, lab.remembered["box"]).click(button="right")


@then(quoted('it offers "{entry:Q}"'))
def _offers(lab: Lab, entry: str) -> None:
    item = lab.ann.page.get_by_role("menuitem", name=re.compile("^" + re.escape(entry), re.IGNORECASE))
    eventually(lambda: _same(item.count() >= 1, True))


# -- the panel ---------------------------------------------------------------------------------------------------


@given(quoted('I am editing "{name:Q}" and the placeholder "{purpose:Q}" is selected'))
def _selected(lab: Lab, name: str, purpose: str) -> None:
    lab.layout(name, slides=2)
    lab.show_in_page()
    edit_layout(lab.ann)
    is_editing(lab.ann, name)
    select(lab.ann, lab.placeholders[purpose])
    lab.remembered["purposes"] = lab.purposes(name)


@when(quoted('I type "{purpose:Q}" as its purpose label'))
def _type_purpose(lab: Lab, purpose: str) -> None:
    field = lab.ann.page.locator("[data-testid=placeholder-purpose]")
    field.click()
    field.press("Control+a")
    field.type(purpose)


@then(quoted('the field says in words that a layout has one placeholder for each purpose, and "{purpose:Q}" is taken'))
def _refused(lab: Lab, purpose: str) -> None:
    said = lab.ann.page.locator("[data-testid=purpose-refused]").inner_text()
    _says(said, f"A layout has one placeholder for each purpose: {purpose}")


@then("nothing on the layout or on the slides has changed")
def _nothing_changed(lab: Lab) -> None:
    assert lab.purposes("Two lists") == lab.remembered["purposes"]
    assert all(len(lab.boxes(lab.placeholders[p])) == 2 for p in PLACES)


@then(quoted('the field says "{purpose:Q}" again'))
def _field_again(lab: Lab, purpose: str) -> None:
    assert lab.ann.page.locator("[data-testid=placeholder-purpose]").input_value() == purpose
    assert lab.ann.page.locator(BAND).count() == 1, "Escape in the field does not leave the editor"


# -- built-in layouts and a new layout ---------------------------------------------------------------------------


@given(quoted('a slide on the layout "{name:Q}"'))
def _on_basic(lab: Lab, name: str) -> None:
    assert name == "Basic", "a new presentation's slide follows Basic"
    lab.show_in_page()


@then(
    quoted(
        'I am told in words that "{name:Q}" is built in and cannot be changed, and that I can make a layout of my own '
        "from it"
    )
)
def _told_built_in(lab: Lab, name: str) -> None:
    dialog = lab.ann.page.locator("[data-testid=built-in-layout]")
    dialog.wait_for()
    _says(dialog.inner_text(), f"“{name}” is built in and cannot be changed.")
    _says(dialog.inner_text(), "You can make a layout of your own from it")


@then(quoted('I am offered "{first:Q}" and "{second:Q}"'))
def _offered_two(lab: Lab, first: str, second: str) -> None:
    dialog = lab.ann.page.locator("[data-testid=built-in-layout]")
    for name in (first, second):
        assert dialog.get_by_role("button", name=name).count() == 1


@when(quoted('I choose "New layout…" and make "{name:Q}"'))
def _make_from_built_in(lab: Lab, name: str) -> None:
    page = lab.ann.page
    page.click("[data-testid=built-in-new-layout]")
    page.fill("[data-testid=new-layout-name]", name)
    page.click("[data-testid=new-layout-make]")


@then(quoted('I am editing "{name:Q}", and the slide still follows "{followed:Q}"'))
def _editing_new(lab: Lab, name: str, followed: str) -> None:
    is_editing(lab.ann, name)
    first = lab.slides()[0]
    assert lab.wire.ok("slide", slide=first)["layout"] == next(
        layout["id"] for layout in lab.listed() if layout["name"] == followed
    )


@given(quoted('a slide on "{name:Q}", which has a logo and the placeholders "Title", "Left list" and "Right list"'))
def _slide_with_logo(lab: Lab, name: str) -> None:
    lab.layout(name, slides=1)
    lab.logo(name)
    lab.show_in_page()


@when("I choose Format ▸ Layout ▸ New layout…")
def _choose_new(lab: Lab) -> None:
    new_layout(lab.ann)


@then(quoted('I am asked for a name and for what it is for, and told that it starts as a copy of "{name:Q}"'))
def _asked(lab: Lab, name: str) -> None:
    dialog = lab.ann.page.locator("[data-testid=new-layout]")
    dialog.wait_for()
    assert dialog.locator("[data-testid=new-layout-name]").is_visible()
    assert dialog.locator("[data-testid=new-layout-purpose]").is_visible()
    _says(dialog.inner_text(), f"Starts as a copy of “{name}”")


@when(quoted('I name it "{name:Q}", say it is for "{purpose:Q}" and choose "Make and edit"'))
def _name_it(lab: Lab, name: str, purpose: str) -> None:
    page = lab.ann.page
    page.fill("[data-testid=new-layout-name]", name)
    page.fill("[data-testid=new-layout-purpose]", purpose)
    page.click("[data-testid=new-layout-make]")


@then(quoted('I am editing "{name:Q}", with the same placeholders and the logo'))
def _copy_opened(lab: Lab, name: str) -> None:
    is_editing(lab.ann, name)
    copy = next(layout["id"] for layout in lab.listed() if layout["name"] == name)
    objects = lab.layout_objects(copy).values()
    assert {o["anchor"].get("purpose") for o in objects} - {None} == set(PLACES)
    assert any(o["kind"] == "image" and o["ref"] for o in objects), "the logo"


@then(quoted('the slide still follows "{name:Q}", and no slide follows the new layout'))
def _still_follows(lab: Lab, name: str) -> None:
    listed = {layout["name"]: layout for layout in lab.listed()}
    assert lab.wire.ok("slide", slide=lab.slides()[0])["layout"] == lab.layouts[name]
    assert listed[name]["slides"] == 1
    assert listed["Two lists with picture"]["slides"] == 0


@given(quoted('a presentation with the layouts "{name:Q}" and "Basic"'))
def _two_layouts(lab: Lab, name: str) -> None:
    lab.layout(name, slides=1)
    lab.show_in_page()


@when(quoted('I choose New layout… and name it "{name:Q}"'))
def _new_named(lab: Lab, name: str) -> None:
    lab.remembered["layouts"] = len(lab.listed())
    new_layout(lab.ann)
    lab.ann.page.locator("[data-testid=new-layout-name]").type(name)


@then("I am told in words that the name is taken, and no layout is made")
def _name_taken(lab: Lab) -> None:
    page = lab.ann.page
    _says(page.locator("[data-testid=new-layout-refused]").inner_text(), "Another layout has the name two lists")
    assert page.locator("[data-testid=new-layout-make]").is_disabled()
    page.keyboard.press("Enter")
    assert len(lab.listed()) == lab.remembered["layouts"]


@given(quoted('a slide on "{name:Q}"'))
def _a_slide_on(lab: Lab, name: str) -> None:
    lab.layout(name, slides=1)
    lab.show_in_page()


@when('I choose New layout…, type a name and choose "Cancel"')
def _cancel(lab: Lab) -> None:
    lab.remembered["layouts"] = len(lab.listed())
    new_layout(lab.ann)
    dialog = lab.ann.page.locator("[data-testid=new-layout]")
    dialog.locator("[data-testid=new-layout-name]").fill("Never made")
    dialog.get_by_role("button", name="Cancel").click()


@then("no new layout is made, and I am still on the slide")
def _nothing_made(lab: Lab) -> None:
    page = lab.ann.page
    eventually(lambda: _same(page.locator("[data-testid=new-layout]").count(), 0))
    assert len(lab.listed()) == lab.remembered["layouts"]
    assert page.locator(BAND).count() == 0
    assert page.locator("[data-testid=slide]").get_attribute("data-slide") == lab.slides()[0]


# -- several people ----------------------------------------------------------------------------------------------


@given("a colleague and I have the same presentation open")
def _colleague(lab: Lab) -> None:
    lab.layout("Two lists", slides=1)
    lab.show_in_page()
    ben = lab.world.join("Ben")
    lab.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()


@when(quoted('we both edit the layout "{name:Q}"'))
def _both_edit(lab: Lab, name: str) -> None:
    for person in (lab.ann, lab.world.people["Ben"]):
        edit_layout(person)
        is_editing(person, name)


@then(quoted('my band says "{said:Q}"'))
def _my_band(lab: Lab, said: str) -> None:
    eventually(lambda: _says(band(lab.ann), said), page=lab.ann.page)


@when('my colleague chooses "Done"')
def _colleague_done(lab: Lab) -> None:
    lab.world.people["Ben"].page.click("[data-testid=layout-done]")


@then("my band no longer counts anybody else")
def _nobody_else(lab: Lab) -> None:
    def check() -> None:
        assert "here" not in band(lab.ann), band(lab.ann)

    eventually(check, page=lab.ann.page)


def slide_x(person: Person, object_id: str) -> float:
    """Where an object drawn on the slide shown begins, in slide units (the slide is 1600 units wide)."""
    box = drawn(person, object_id).bounding_box()
    slide = person.page.locator("[data-testid=slide]").bounding_box()
    assert box and slide, f"{object_id} is not drawn"
    return (box["x"] - slide["x"]) * 1600 / slide["width"]


def refusals(person: Person) -> list[str]:
    """The notices that say something was refused or is held by somebody else."""
    return [n for n in person.notices() if re.search(r"cannot|could not|is holding|holds it|not allowed", n, re.I)]


@given(quoted('a colleague and I have the same presentation open, with three slides on "{name:Q}"'))
def _colleague_and_three(lab: Lab, name: str) -> None:
    lab.layout(name, slides=3)
    lab.show_in_page()
    ben = lab.world.join("Ben")
    lab.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    ben.page.locator(SLIDE_TABS).nth(1).click()


@when(quoted('I edit the layout "{name:Q}" and my colleague types in the left list of the second slide'))
def _edit_while_typing(lab: Lab, name: str) -> None:
    edit_layout(lab.ann)
    is_editing(lab.ann, name)
    ben = lab.world.people["Ben"]
    box = lab.boxes(lab.placeholders["Left list"])[lab.slides()[1]]["id"]
    lab.remembered["box"] = box
    drawn(ben, box).dblclick()
    ben.page.wait_for_selector("[data-testid=paragraph-editor]")
    ben.page.keyboard.type("Oranges")
    ben.page.keyboard.press("Enter")  # the words are kept; the box stays selected, held by Ben
    eventually(lambda: _same(lab.slide_objects(lab.slides()[1])[box]["paragraph"]["text"], "Oranges"))
    held = ben.page.locator(f'.objects .obj.selected[data-id="{box}"]')
    eventually(lambda: _same(held.count(), 1), page=ben.page)  # Ben still holds the box while the layout moves


@then(
    quoted('neither of us is stopped, and when I move the placeholder "{purpose:Q}" my colleague\'s text moves with it')
)
def _neither_stopped(lab: Lab, purpose: str) -> None:
    placeholder = lab.placeholders[purpose]
    move_right(lab.ann, placeholder)

    def moved() -> None:
        now = lab.layout_objects("Two lists")[placeholder]["anchor"]["x"]
        assert now > PLACES[purpose][0], f"still at {now}"
        lab.remembered["x"] = now

    eventually(moved)

    def carried() -> None:
        box = lab.slide_objects(lab.slides()[1])[lab.remembered["box"]]
        assert (box["anchor"]["x"], box["paragraph"]["text"]) == (lab.remembered["x"], "Oranges")

    eventually(carried)
    for person in (lab.ann, lab.world.people["Ben"]):
        assert refusals(person) == [], f"{person.name} was stopped: {refusals(person)}"


@then("the slide shows that text in the new place for both of us")
def _shown_for_both(lab: Lab) -> None:
    ben, box, x = lab.world.people["Ben"], lab.remembered["box"], lab.remembered["x"]
    eventually(lambda: _same(abs(slide_x(ben, box) - x) < 2, True), page=ben.page)
    assert "Oranges" in drawn(ben, box).inner_text()
    lab.ann.page.click("[data-testid=layout-done]")
    lab.ann.page.locator(SLIDE_TABS).nth(1).click()
    eventually(lambda: _same(abs(slide_x(lab.ann, box) - x) < 2, True), page=lab.ann.page)
    assert "Oranges" in drawn(lab.ann, box).inner_text()


# -- what shows where: the show, print and an export ---------------------------------------------------------------
#: A slide is 1600 units wide; a PowerPoint slide of 16:9 is 12192000 EMU wide.
EMU_PER_UNIT = 12192000 / 1600
#: What an element of the page draws: its words, its pictures and the elements drawn with a dashed line.
DRAWN_ON_SCREEN = """el => {
  const dashed = (e) => [getComputedStyle(e).outlineStyle, getComputedStyle(e).borderStyle].includes('dashed')
  return { words: el.innerText.trim(), pictures: el.querySelectorAll('img').length,
           dashed: [...el.querySelectorAll('*')].filter(dashed).length }
}"""


def end_show(page) -> None:
    """End the show with its own button: in Firefox the first Escape only leaves full screen, the browser keeps it."""
    page.locator("[data-testid=show]").get_by_role("button", name="End the show").click()
    page.locator("[data-testid=show]").wait_for(state="detached")


def show_slide_one(person: Person) -> dict:
    """Start the show on the first slide and say what its audience view draws: its words, pictures and dashed lines."""
    page = person.page
    page.click('[data-tool="present"]')
    shown = page.locator("[data-testid=show-slide]").first
    shown.wait_for()
    seen = shown.evaluate(DRAWN_ON_SCREEN)
    end_show(page)
    return seen


def print_pages(person: Person) -> dict:
    """File ▸ Print…: what its pages draw, its words, pictures and dashed lines; then closed again."""
    page = person.page
    person.menu("File", "Print…")
    page.wait_for_selector("[data-testid=print-print]:not([disabled])", timeout=30000)
    seen = page.eval_on_selector(
        "[data-testid=print-pages]",
        """el => ({ words: [...el.querySelectorAll('.page svg text')].map(t => t.textContent).join(' ').trim(),
                    pictures: el.querySelectorAll('.page svg image').length,
                    dashed: el.querySelectorAll('.page svg [stroke-dasharray]').length })""",
    )
    page.click("[data-testid=print-close]")
    page.wait_for_selector("[data-testid=print-preview]", state="detached")
    return seen


def export_pptx(person: Person, folder: Path) -> Presentation:
    """File ▸ Manage ▸ Export…, PowerPoint: the file the browser is given, read."""
    page = person.page
    person.menu("File", "Manage")
    page.click('.menus [role=menuitem]:has-text("Export…")')
    page.select_option("[data-testid=export-format]", "pptx")
    with page.expect_download(timeout=30000) as taken:
        page.click('.modal button:text-is("Export")')
    target = folder / "exported.pptx"
    taken.value.save_as(target)
    page.keyboard.press("Escape")
    return Presentation(io.BytesIO(target.read_bytes()))


def at(shape, place: tuple[int, int, int, int]) -> bool:
    """Is a shape of the export where ``place`` (slide units) is?"""
    x, y, *_ = place
    near = EMU_PER_UNIT * 2
    return abs((shape.left or 0) - x * EMU_PER_UNIT) < near and abs((shape.top or 0) - y * EMU_PER_UNIT) < near


def nothing_there(lab: Lab, place: tuple[int, int, int, int], hint: str, tmp_path: Path) -> None:
    """Nothing of an empty box at ``place`` in the show, in print or in an export: no words, no picture, no frame."""
    shown = show_slide_one(lab.ann)
    assert shown == {"words": "", "pictures": 0, "dashed": 0}, f"the show draws {shown}"
    printed = print_pages(lab.ann)
    assert printed == {"words": "", "pictures": 0, "dashed": 0}, f"print draws {printed}"
    slide = export_pptx(lab.ann, tmp_path).slides[0]
    there = [shape.name for shape in slide.shapes if at(shape, place)]
    assert there == [], f"the export has {there} where the box is"
    words = [shape.text_frame.text for shape in slide.shapes if shape.has_text_frame and shape.text_frame.text]
    assert not any(hint in w for w in words), f"the export says {words}"
    assert not [shape for shape in slide.shapes if shape.shape_type == MSO_SHAPE_TYPE.PICTURE]


@given(quoted('a slide on "{name:Q}" whose right list is empty'))
def _right_list_empty(lab: Lab, name: str) -> None:
    lab.layout(name, slides=1)
    lab.show_in_page()


@then(quoted('in the editor of "{name:Q}" the right list shows "{hint:Q}"'))
def _hint_in_editor(lab: Lab, name: str, hint: str) -> None:
    edit_layout(lab.ann)
    is_editing(lab.ann, name)
    _says(drawn(lab.ann, lab.placeholders["Right list"]).inner_text(), hint)
    lab.remembered["hint"] = hint
    lab.ann.page.click("[data-testid=layout-done]")


@then("on the slide, while I edit, its empty right list shows the hint")
def _hint_on_slide(lab: Lab) -> None:
    box = lab.boxes(lab.placeholders["Right list"])[lab.slides()[0]]
    assert box["paragraph"]["text"] == ""
    eventually(lambda: _says(drawn(lab.ann, box["id"]).inner_text(), lab.remembered["hint"]))


@then("in the slide show, in print and in an export there is nothing where the right list is")
def _right_list_nowhere(lab: Lab, tmp_path: Path) -> None:
    nothing_there(lab, PLACES["Right list"], lab.remembered["hint"], tmp_path)


@given(quoted('a slide on "{name:Q}" with no picture put in'))
def _picture_not_put_in(lab: Lab, name: str) -> None:
    lab.layout(name, slides=1, purposes=("Title",))
    lab.remembered["picture"] = lab.placeholder(name, "Picture", kind="picture")
    lab.show_in_page()


@then(quoted('while I edit, the slide shows the dashed frame with the hint "{hint:Q}"'))
def _dashed_frame(lab: Lab, hint: str) -> None:
    box = lab.boxes(lab.remembered["picture"])[lab.slides()[0]]
    assert box["kind"] == "image" and box["ref"] is None
    place = drawn(lab.ann, box["id"]).locator(".picture-place")
    eventually(lambda: _same(place.inner_text().strip(), hint))
    assert place.evaluate("e => getComputedStyle(e).outlineStyle") == "dashed"
    lab.remembered["hint"] = hint


@then("in the slide show, in print and in an export there is no frame, no hint and no box there")
def _picture_nowhere(lab: Lab, tmp_path: Path) -> None:
    nothing_there(lab, (300, 300, 400, 200), lab.remembered["hint"], tmp_path)
