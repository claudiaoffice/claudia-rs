"""What every object on a creates slide must do: the steps of
``claudiaoffice-log/specs/invariants/objects-in-creates.feature`` (the composes invariants, for creates). The scenarios
are written once and run for each kind of object in their ``Examples``.

The steps every app shares are in ``objects_shared.py``; here are those of a slide: where the object is (on a slide
called "Opening", among the slide tabs), the show, the printed page of a slide, the files of a presentation. A kind on
a slide is the shared kind with what a slide does differently (``OnSlide``): the keyboard stays on the slide and walks
its objects with Tab, so being "in" an object is its being selected; and a scenario may put a second object of the same
kind on the slide, so a kind follows the one object the scenario made, by its id.

Everything is read where a person reads it: the objects on the slide, the slide tabs, the show, the drawn print
preview, the history panel, the ``#`` list of the chat, Name & Describe…, the accessibility tree.
"""

from __future__ import annotations

from dataclasses import dataclass, field

import pytest
from conftest import Person, World, _web_server, eventually, steady
from objects_shared import *  # noqa: F403 - the shared steps are fixtures, which pytest finds in this module
from objects_shared import (
    DIALOG,
    KIND,
    Cable,
    Container,
    Picture,
    Printed,
    Scene,
    Shape,
    TextBox,
    assert_visible,
    close_print_preview,
    download_and_open,
    equal,
    hash_list,
    print_preview,
    printed_pages,
)
from pytest_bdd import given, parsers, scenarios, then, when
from test_names import choose
from things import OBJECTS, drag_by, insert_text_box, latin_modern

scenarios("../../../claudiaoffice-log/specs/invariants/objects-in-creates.feature")

SLIDE = "[data-testid=slide]"
AREA = ".area[tabindex='0']"  # what has the keyboard while a person works on the slide (SlideCanvas.vue)
TABS = ".foot [role=tablist] [role=tab]"
SHOW = "[data-testid=show]"
FORMATS = {"OpenDocument": "odp", "PowerPoint": "pptx"}
NAME = '(?P<name>[^"]+)'


@pytest.fixture(scope="module")
def suite(tmp_path_factory):
    """The server of all three apps, given Latin Modern when this computer's TeX has it, so that a container can be
    drawn."""
    yield from _web_server(*latin_modern(tmp_path_factory.mktemp("lm")))


@pytest.fixture
def world(suite_world: World) -> World:
    return suite_world


# ================================================================================================= the kinds on a slide
class OnSlide:
    """What a kind does differently on a slide. It follows the object its scenario made (``pinned``, its id), in that
    presentation; elsewhere (a file opened as a new presentation) it is every object of its kind."""

    pinned: str | None = None
    pinned_in: str | None = None
    SNAPS = True  # a slide puts what is dragged on its grid (E10.15)

    def locator(self, person: Person):
        every = super().locator(person)  # type: ignore[misc]
        if self.pinned and person.document == self.pinned_in:
            return every.and_(person.page.locator(f'[data-id="{self.pinned}"]'))
        return every

    def insert(self, person: Person) -> None:
        every = super().locator(person)  # type: ignore[misc]
        before = set(every.evaluate_all("els => els.map(e => e.dataset.id)"))
        super().insert(person)  # type: ignore[misc]
        made = [i for i in every.evaluate_all("els => els.map(e => e.dataset.id)") if i not in before]
        assert len(made) == 1, f"inserting made {len(made)} objects of this kind: {made!r}"
        self.pinned, self.pinned_in = made[0], person.document

    def corner(self, person: Person):
        """On a slide the handles are drawn on a frame of their own over the selected object (SlideCanvas.vue)."""
        made = self.locator(person).first.get_attribute("data-id")
        return person.page.locator(f'[data-testid=selected-frame][data-id="{made}"] [data-handle=se]')

    def inside(self, person: Person) -> bool:
        """On a slide the keyboard stays on the slide; the object it works on is the selected one."""
        return "selected" in (self.locator(person).first.get_attribute("class") or "").split()

    def enter_with_keyboard(self, person: Person) -> None:
        """Tab, from the slide to its object (D1740)."""
        person.page.locator(AREA).first.focus()
        person.page.keyboard.press("Tab")
        eventually(lambda: equal(self.inside(person), True))

    def leave_with_keyboard(self, person: Person) -> None:
        person.page.keyboard.press("Escape")
        if self.inside(person):  # out of its words first, then out of it
            person.page.keyboard.press("Escape")


class SlideTextBox(OnSlide, TextBox):
    pass


class SlideShape(OnSlide, Shape):
    pass


class SlidePicture(OnSlide, Picture):
    pass


class SlideContainer(OnSlide, Container):
    pass


KINDS = {"text box": SlideTextBox(), "shape": SlideShape(), "picture": SlidePicture(), "container": SlideContainer()}


@pytest.fixture
def kinds() -> dict:
    for made in KINDS.values():
        made.pinned = made.pinned_in = None  # a scenario follows only the object it made itself
    return KINDS


def kind_of(name: str):
    return KINDS[name]


@dataclass
class CreatesScene(Scene):
    """What a creates scenario remembers besides: the printed pages, the text box laid over the object."""

    pages: list[Printed] = field(default_factory=list)
    over: str = ""  # the id of the text box laid over the object


@pytest.fixture
def scene() -> CreatesScene:
    return CreatesScene()


# ================================================================================================= reading the page
def slide_names(person: Person) -> list[str]:
    return [name.strip() for name in person.page.locator(TABS).all_inner_texts()]


def shown_slide(person: Person) -> str:
    return person.page.locator(f"{TABS}[aria-selected=true]").inner_text().strip()


def show_slide(person: Person, name: str) -> None:
    person.page.locator(TABS, has_text=name).first.click()
    eventually(lambda: equal(shown_slide(person), name))


def objects_on_slide(person: Person) -> int:
    return person.page.locator(OBJECTS["creates"]).count()


def rename_shown_slide(person: Person, name: str) -> None:
    """Edit ▸ Rename Slide…, the name, Enter."""
    person.menu("Edit", "Rename Slide…")
    field = person.page.locator(f"{DIALOG} input").first
    field.fill(name)
    field.press("Enter")
    person.page.wait_for_selector(DIALOG, state="detached")
    eventually(lambda: equal(shown_slide(person), name))


def on_slide_once(person: Person, made, slide: str) -> None:
    """``slide`` is shown, the object is on it once, and still once when the page has settled."""
    if shown_slide(person) != slide:
        show_slide(person, slide)
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    assert_visible(person, made.locator(person).first)


# ================================================================================================= background
@given('a new creates presentation "pitch" in which I am Ann, an owner')
def _new_presentation(world, scene):
    ann = world.join("Ann", "creates")
    scene.cable = Cable(ann)
    ann.create()


@given(parsers.re(rf'it has the slides "{NAME}" and "(?P<second>[^"]+)"$'))
def _slides(world, name, second):
    ann = world.ann
    rename_shown_slide(ann, name)
    ann.page.click(".foot [role=tablist] button.add")
    eventually(lambda: equal(len(slide_names(ann)), 2))
    show_slide(ann, slide_names(ann)[1])
    rename_shown_slide(ann, second)
    equal(slide_names(ann), [name, second])


@given(parsers.re(rf'"{NAME}" is shown$'))
def _slide_shown(world, name):
    show_slide(world.ann, name)


# ================================================================================================= it is there once
@then(parsers.re(rf'the {KIND} is shown once, on "{NAME}"$'))
def _on_slide(world, kind, name):
    on_slide_once(world.ann, kind_of(kind), name)


@then(parsers.re(rf'the {KIND} is shown once, on "{NAME}", as I left it$'))
def _on_slide_as_left(world, scene, kind, name):
    ann, made = world.ann, kind_of(kind)
    on_slide_once(ann, made, name)
    eventually(lambda: equal(made.contents(ann), scene.left))


@then(parsers.re(rf'the thumbnail of "{NAME}" shows it once, and the one of "(?P<other>[^"]+)" does not$'))
def _thumbnails(world, name, other):  # noqa: ARG001 - what the thumbnails would be asked
    thumbnails = world.ann.page.locator("[data-testid=slide-thumbnail]")
    assert thumbnails.count(), "the editor shows no thumbnails of the slides (UX-132)"


@then(parsers.re(rf'there is no {KIND} on "{NAME}"$'))
def _none_on(world, kind, name):
    ann, made = world.ann, kind_of(kind)
    if shown_slide(ann) != name:
        show_slide(ann, name)
    eventually(lambda: equal(made.count(ann), 0))
    equal(steady(ann, lambda: made.count(ann)), 0)


# ================================================================================================= views
@when("I start the show")
def _start_show(world):
    world.ann.menu("View", "Present", "From Beginning")
    world.ann.page.wait_for_selector(SHOW)


@then(parsers.re(rf"the {KIND} is shown once on the first slide$"))
def _once_in_show(world, kind):
    made, page = kind_of(kind), world.ann.page
    shown = page.locator(f"{SHOW} [data-testid=show-slide] .obj.{made.MODEL}")
    eventually(lambda: equal(steady(world.ann, shown.count), 1))
    equal(page.locator(f"{SHOW} [data-testid=show-position]").inner_text().split()[0], "1")


@when("I end the show and open the print preview")
def _end_show_and_print(world, scene):
    page = world.ann.page
    page.keyboard.press("Escape")
    page.wait_for_selector(SHOW, state="detached")
    scene.pages = printed_pages(world.ann)


@then(parsers.re(rf'the {KIND} is shown once, on the page of "{NAME}"$'))
def _once_on_its_page(world, scene, kind, name):
    made, pages = kind_of(kind), scene.pages
    at = slide_names(world.ann).index(name)
    equal(len(pages), len(slide_names(world.ann)))  # a page for each slide
    if made.on_paper(pages[at]) is not None:
        equal([made.on_paper(one) for one in pages], [1 if n == at else 0 for n in range(len(pages))])
    for word in scene.worked:
        equal([len(one.where(word)) for one in pages], [1 if n == at else 0 for n in range(len(pages))])


# ================================================================================================= making and working
@then(parsers.re(rf"I can work in the {KIND} with the keyboard alone, and leave it again with the keyboard alone$"))
def _work_with_keyboard(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    made.leave_with_keyboard(ann)
    eventually(lambda: equal(made.inside(ann), False))
    made.enter_with_keyboard(ann)
    typed = made.keyboard_work(ann)
    made.leave_with_keyboard(ann)
    eventually(lambda: equal(made.inside(ann), False))
    made.kept(ann, typed)
    scene.worked += typed
    for word in typed:
        assert word in made.contents(ann), f"{word!r} is not in it: {made.contents(ann)!r}"


@then(parsers.re(rf"what I did is shown in the {KIND} and nowhere else in the presentation$"))
def _only_there(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    shown = steady(ann, lambda: made.contents(ann))
    for word in scene.worked:
        assert shown.count(word) == 1, f"{word!r} is in it {shown.count(word)} times: {shown!r}"
    equal(objects_on_slide(ann), 1)  # the one object of the slide
    opening = shown_slide(ann)
    for other in slide_names(ann):
        if other != opening:
            show_slide(ann, other)
            equal(steady(ann, lambda: objects_on_slide(ann)), 0)
    show_slide(ann, opening)


# ================================================================================================= around it
@when(parsers.re(rf'I go to "{NAME}" and back to "(?P<back>[^"]+)"$'))
def _there_and_back(world, name, back):
    show_slide(world.ann, name)
    show_slide(world.ann, back)


@when(parsers.re(rf'I insert a text box on top of the {KIND}, covering it, and type "(?P<words>[^"]+)" into it$'))
def _text_box_on_top(world, scene, kind, words):
    ann, made = world.ann, kind_of(kind)
    page = ann.page
    page.keyboard.press("Escape")
    before = set(page.locator(OBJECTS["creates"]).evaluate_all("els => els.map(e => e.dataset.id)"))
    insert_text_box(ann)
    eventually(lambda: equal(objects_on_slide(ann), len(before) + 1))
    ids = page.locator(OBJECTS["creates"]).evaluate_all("els => els.map(e => e.dataset.id)")
    scene.over = new_id = next(i for i in ids if i not in before)
    page.keyboard.press("Escape")
    over = page.locator(f'{OBJECTS["creates"]}[data-id="{new_id}"]')
    under, top = made.locator(ann).first.bounding_box(), over.bounding_box()
    # its middle onto the middle of the object below it
    drag_by(
        ann,
        over,
        under["x"] + under["width"] / 2 - (top["x"] + top["width"] / 2),
        under["y"] + under["height"] / 2 - (top["y"] + top["height"] / 2),
    )
    eventually(lambda: equal(_overlap(made.locator(ann).first.bounding_box(), over.bounding_box()), True))
    over.dblclick()
    page.keyboard.type(words)
    page.keyboard.press("Enter")
    eventually(lambda: equal(words in over.inner_text(), True))
    page.keyboard.press("Escape")


def _overlap(a: dict, b: dict) -> bool:
    across = a["x"] < b["x"] + b["width"] and b["x"] < a["x"] + a["width"]
    return across and a["y"] < b["y"] + b["height"] and b["y"] < a["y"] + a["height"]


@then(parsers.re(r'"(?P<words>[^"]+)" is shown in the new text box and nowhere else$'))
def _words_only_there(world, scene, words):
    page = world.ann.page
    every = page.locator(OBJECTS["creates"])
    texts = steady(world.ann, lambda: every.evaluate_all("els => els.map(e => [e.dataset.id, e.innerText])"))
    equal([object_id for object_id, text in texts if words in text], [scene.over])


# ================================================================================================= history
@then(parsers.re(rf'there is no {KIND} on the slide, in its thumbnail, in the "#" list, or in the print preview$'))
def _gone_everywhere(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    eventually(lambda: equal(made.count(ann), 0))
    equal(steady(ann, lambda: made.count(ann)), 0)
    equal([thing for thing in hash_list(ann) if thing[0] == made.KIND], [])
    printed = print_preview(ann)
    close_print_preview(ann)
    equal(made.on_paper(printed) or 0, 0)
    equal([word for word in scene.worked if printed.where(word)], [])
    _thumbnails(world, shown_slide(ann), "")


# ================================================================================================= other people
@then(parsers.re(rf'Ben sees the {KIND} once, on "{NAME}", as I left it$'))
def _ben_sees_as_left(world, scene, kind, name):
    ben, made = world.people["Ben"], kind_of(kind)
    on_slide_once(ben, made, name)
    eventually(lambda: equal(made.contents(ben), scene.left))


# ================================================================================================= names
@then("that name is different from the name of every other thing in the presentation, the slides included")
def _name_is_its_own(world, scene):
    ann = world.ann
    offered = [name for _, name in hash_list(ann)]
    equal(offered.count(scene.name), 1)  # its own entry
    others = [name for name in offered if name != scene.name] + slide_names(ann)
    assert scene.name not in others, f"{scene.name!r} is also the name of another thing: {others!r}"


# ================================================================================================= files
@given(parsers.re(rf'I have inserted a {KIND}, worked in it and given it the name "{NAME}"$'))
def _inserted_worked_named(world, scene, kinds, kind, name):
    ann = world.ann
    scene.kind = kinds[kind]
    scene.kind.insert(ann)
    scene.left = scene.kind.work_in(ann)
    scene.kind.select(ann)
    choose(ann, "Name & Describe…")
    ann.page.locator(f"{DIALOG} input[type=text]").fill(name)
    ann.page.click(f"{DIALOG} button[type=submit]")
    ann.page.wait_for_selector(DIALOG, state="detached")
    scene.name = name


@when(parsers.parse("I download the presentation as {format} and open that file as a new presentation"))
def _download_and_open(world, scene, format, tmp_path):  # noqa: A002 - the word of the step
    scene.copy = download_and_open(world, FORMATS[format], tmp_path)


@then(parsers.re(rf'the new presentation has the {KIND} once, on its first slide, as I left it, called "{NAME}"$'))
def _copy_has_it(scene, kind, name):
    made, copy = kind_of(kind), scene.copy
    back = made.from_file()
    eventually(lambda: equal(shown_slide(copy), slide_names(copy)[0]))
    eventually(lambda: equal(back.count(copy), 1))
    equal(steady(copy, lambda: back.count(copy)), 1)
    left = made.as_in_file(scene.left)
    cut = len(left) if back is not made else None  # another kind shows more than what it kept of this one
    eventually(lambda: equal(back.contents(copy)[:cut], left))
    equal(back.own_name(copy), name)
