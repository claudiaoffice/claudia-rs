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
from objects_on_slides import *  # noqa: F403 - the steps of a slide are fixtures too
from objects_on_slides import (
    TABS,
    SlideContainer,
    SlidePicture,
    SlideShape,
    SlideTextBox,
    objects_on_slide,
    show_tab,
    shown_tab,
    tab_names,
)
from objects_shared import *  # noqa: F403 - the shared steps are fixtures, which pytest finds in this module
from objects_shared import (
    DIALOG,
    KIND,
    Cable,
    Printed,
    Scene,
    assert_visible,
    close_print_preview,
    download_and_open,
    equal,
    hash_list,
    printed_pages,
)
from pytest_bdd import given, parsers, scenarios, then, when
from test_names import choose
from things import latin_modern

scenarios("../../../claudiaoffice-log/specs/invariants/objects-in-creates.feature")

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
    over: str = ""  # the id of the text box laid over the object (objects_on_slides.py)
    tabs: list[str] = field(default_factory=list)  # the slide tabs, read before the print preview covers them


@pytest.fixture
def scene() -> CreatesScene:
    return CreatesScene()


# ================================================================================================= reading the page
def rename_shown_tab(person: Person, name: str) -> None:
    """Edit ▸ Rename Slide…, the name, Enter."""
    person.menu("Edit", "Rename Slide…")
    field = person.page.locator(f"{DIALOG} input").first
    field.fill(name)
    field.press("Enter")
    person.page.wait_for_selector(DIALOG, state="detached")
    eventually(lambda: equal(shown_tab(person), name))


def on_slide_once(person: Person, made, slide: str) -> None:
    """``slide`` is shown, the object is on it once, and still once when the page has settled."""
    if shown_tab(person) != slide:
        show_tab(person, slide)
    eventually(lambda: equal(made.count(person), 1))
    equal(steady(person, lambda: made.count(person)), 1)
    assert_visible(person, made.locator(person).first, made.area(person))


# ================================================================================================= background
@given('a new creates presentation "pitch" in which I am Ann, an owner')
def _new_presentation(world, scene):
    ann = world.join("Ann", "creates")
    scene.cable = Cable(ann)
    ann.create()


@given(parsers.re(rf'it has the slides "{NAME}" and "(?P<second>[^"]+)"$'))
def _slides(world, name, second):
    ann = world.ann
    rename_shown_tab(ann, name)
    ann.page.click(".foot [role=tablist] button.add")
    eventually(lambda: equal(len(tab_names(ann)), 2))
    show_tab(ann, tab_names(ann)[1])
    rename_shown_tab(ann, second)
    equal(tab_names(ann), [name, second])


@given(parsers.re(rf'"{NAME}" is shown$'))
def _slide_shown(world, name):
    show_tab(world.ann, name)


# ================================================================================================= it is there once
@then(parsers.re(rf'the {KIND} is shown once, on "{NAME}"$'))
def _on_slide(world, kind, name):
    on_slide_once(world.ann, kind_of(kind), name)


@then(parsers.re(rf'the {KIND} is shown once, on "{NAME}", as I left it$'))
def _on_slide_as_left(world, scene, kind, name):
    ann, made = world.ann, kind_of(kind)
    on_slide_once(ann, made, name)
    eventually(lambda: equal(made.contents(ann), scene.left))


def in_thumbnail(person: Person, made, slide: str) -> int:
    """How many of the kind the thumbnail of ``slide`` draws (the strip above the slide tabs, UX-132)."""
    names = tab_names(person)
    slide_id = person.page.locator(TABS).nth(names.index(slide)).get_attribute("data-thing")
    thumbnail = person.page.locator(f'[data-testid=slide-thumbnail][data-slide="{slide_id}"]')
    return thumbnail.locator(f".thumb-obj.{made.MODEL}").count()


@then(parsers.re(rf'the thumbnail of "{NAME}" shows it once, and the one of "(?P<other>[^"]+)" does not$'))
def _thumbnails(world, scene, name, other):
    ann, made = world.ann, scene.kind
    eventually(lambda: equal((in_thumbnail(ann, made, name), in_thumbnail(ann, made, other)), (1, 0)))
    equal(steady(ann, lambda: (in_thumbnail(ann, made, name), in_thumbnail(ann, made, other))), (1, 0))


@then(parsers.re(rf'there is no {KIND} on "{NAME}"$'))
def _none_on(world, kind, name):
    ann, made = world.ann, kind_of(kind)
    if shown_tab(ann) != name:
        show_tab(ann, name)
    eventually(lambda: equal(made.count(ann), 0))
    equal(steady(ann, lambda: made.count(ann)), 0)


# ================================================================================================= views
@when("I start the show")
def _start_show(world):
    # the Present button of the tool bar, from the slide shown ("Opening", the first)
    world.ann.page.click("[data-tool=present]")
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
    scene.tabs = tab_names(world.ann)
    scene.pages = printed_pages(world.ann)


@then(parsers.re(rf'the {KIND} is shown once, on the page of "{NAME}"$'))
def _once_on_its_page(world, scene, kind, name):
    made, pages = kind_of(kind), scene.pages
    at = scene.tabs.index(name)
    equal(len(pages), len(scene.tabs))  # a page for each slide
    if made.on_paper(pages[at]) is not None:
        counts = [made.on_paper(one) for one in pages]
        base = min(counts)  # what every page has of its own (a printed slide's frame is a drawing too)
        equal([count - base for count in counts], [1 if n == at else 0 for n in range(len(pages))])
    for word in scene.worked:
        equal([len(one.where(word)) for one in pages], [1 if n == at else 0 for n in range(len(pages))])


# ================================================================================================= making and working
@then(parsers.re(rf"what I did is shown in the {KIND} and nowhere else in the presentation$"))
def _only_there(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    shown = steady(ann, lambda: made.contents(ann))
    for word in scene.worked:
        assert shown.count(word) == 1, f"{word!r} is in it {shown.count(word)} times: {shown!r}"
    equal(objects_on_slide(ann), 1)  # the one object of the slide
    opening = shown_tab(ann)
    for other in tab_names(ann):
        if other != opening:
            show_tab(ann, other)
            equal(steady(ann, lambda: objects_on_slide(ann)), 0)
    show_tab(ann, opening)


# ================================================================================================= history
@then(parsers.re(rf'there is no {KIND} on the slide, in its thumbnail, in the "#" list, or in the print preview$'))
def _gone_everywhere(world, scene, kind):
    ann, made = world.ann, kind_of(kind)
    eventually(lambda: equal(made.count(ann), 0))
    equal(steady(ann, lambda: made.count(ann)), 0)
    equal([thing for thing in hash_list(ann) if thing[0] == made.KIND], [])
    pages = printed_pages(ann)
    close_print_preview(ann)
    counts = [made.on_paper(page) or 0 for page in pages]
    equal(counts, [min(counts)] * len(pages))  # each page has only what every printed slide has (its frame)
    equal([word for word in scene.worked if any(page.where(word) for page in pages)], [])
    eventually(lambda: equal(in_thumbnail(ann, made, shown_tab(ann)), 0))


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
    others = [name for name in offered if name != scene.name] + tab_names(ann)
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
    eventually(lambda: equal(shown_tab(copy), tab_names(copy)[0]))
    eventually(lambda: equal(back.count(copy), 1))
    equal(steady(copy, lambda: back.count(copy)), 1)
    left = made.as_in_file(scene.left)
    cut = len(left) if back is not made else None  # another kind shows more than what it kept of this one
    eventually(lambda: equal(back.contents(copy)[:cut], left))
    equal(back.own_name(copy), name)
