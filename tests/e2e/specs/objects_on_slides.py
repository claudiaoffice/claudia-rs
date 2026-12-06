"""What a slide does with its objects, the same on a creates slide and on a slide tab of computes (which is drawn as a
creates slide is): the kinds on a slide, the tabs, and the steps of working on and around an object there. Not a test
file: ``test_objects_in_creates.py`` and ``test_objects_in_computes.py`` import everything from here with ``*``.

A kind on a slide is the shared kind with what a slide does differently (``OnSlide``): the keyboard stays on the slide
and walks its objects with Tab, so being "in" an object is its being selected; a slide puts what is dragged on its
grid; and a scenario may lay a second object of the same kind over it, so a kind follows the one object its scenario
made, by its id.
"""

from __future__ import annotations

from conftest import Person, eventually, steady
from objects_shared import KIND, Container, Picture, Shape, TextBox, equal
from playwright.sync_api import TimeoutError as PlaywrightTimeout
from pytest_bdd import parsers, then, when
from things import drag_by, insert_text_box

SLIDE_OBJECTS = "[data-testid=slide] .obj"
AREA = ".area[tabindex='0']"  # what has the keyboard while a person works on the slide (SlideCanvas.vue)
TABS = ".foot [role=tablist] [role=tab]"
NAME = '(?P<name>[^"]+)'


class OnSlide:
    """What a kind does differently on a slide. It follows the object its scenario made (``pinned``, its id), in that
    presentation; elsewhere (a file opened as a new presentation) it is every object of its kind."""

    pinned: str | None = None
    pinned_in: str | None = None
    SNAPS = True  # a slide puts what is dragged on its grid (E10.15)

    def every(self, person: Person):
        """Every object of its kind on the slide shown (a creates slide, or a slide tab of computes)."""
        return person.page.locator(f"{SLIDE_OBJECTS}.{self.MODEL}")  # type: ignore[attr-defined]

    def locator(self, person: Person):
        every = self.every(person)
        if self.pinned and person.document == self.pinned_in:
            return every.and_(person.page.locator(f'[data-id="{self.pinned}"]'))
        return every

    def insert(self, person: Person) -> None:
        every = self.every(person)
        before = set(every.evaluate_all("els => els.map(e => e.dataset.id)"))
        super().insert(person)  # type: ignore[misc]
        made = [i for i in every.evaluate_all("els => els.map(e => e.dataset.id)") if i not in before]
        assert len(made) == 1, f"inserting made {len(made)} objects of this kind: {made!r}"
        self.pinned, self.pinned_in = made[0], person.document

    home: str | None = None  # the tab it was put on, when the document has more than one (computes)

    def area(self, person: Person) -> str:  # noqa: ARG002 - the same in every app
        return "[data-testid=slide]"

    def go_home(self, person: Person) -> None:
        if self.home and shown_tab(person) != self.home:
            show_tab(person, self.home)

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


# ================================================================================================= the tabs
def tab_names(person: Person) -> list[str]:
    return [name.strip() for name in person.page.locator(TABS).all_inner_texts()]


def shown_tab(person: Person) -> str:
    return person.page.locator(f"{TABS}[aria-selected=true]").inner_text().strip()


def show_tab(person: Person, name: str) -> None:
    person.page.locator(TABS, has_text=name).first.click()
    eventually(lambda: equal(shown_tab(person), name))


def objects_on_slide(person: Person) -> int:
    return person.page.locator(SLIDE_OBJECTS).count()


# ================================================================================================= working on a slide
@then(parsers.re(rf"I can work in the {KIND} with the keyboard alone, and leave it again with the keyboard alone$"))
def _work_with_keyboard(world, scene, kinds, kind):
    ann, made = world.ann, kinds[kind]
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


# ================================================================================================= around it
@when(parsers.re(rf'I go to "{NAME}" and back to "(?P<back>[^"]+)"$'))
def _there_and_back(world, name, back):
    show_tab(world.ann, name)
    show_tab(world.ann, back)


@when(parsers.re(rf'I insert a text box on top of the {KIND}, covering it, and type "(?P<words>[^"]+)" into it$'))
def _text_box_on_top(world, scene, kinds, kind, words):
    ann, made = world.ann, kinds[kind]
    page = ann.page
    page.keyboard.press("Escape")
    before = set(page.locator(SLIDE_OBJECTS).evaluate_all("els => els.map(e => e.dataset.id)"))
    insert_text_box(ann)
    eventually(lambda: equal(objects_on_slide(ann), len(before) + 1))
    ids = page.locator(SLIDE_OBJECTS).evaluate_all("els => els.map(e => e.dataset.id)")
    scene.over = new_id = next(i for i in ids if i not in before)
    page.keyboard.press("Escape")
    over = page.locator(f'{SLIDE_OBJECTS}[data-id="{new_id}"]')
    under, top = made.locator(ann).first.bounding_box(), over.bounding_box()
    # its middle onto the middle of the object below it
    drag_by(
        ann,
        over,
        under["x"] + under["width"] / 2 - (top["x"] + top["width"] / 2),
        under["y"] + under["height"] / 2 - (top["y"] + top["height"] / 2),
    )
    eventually(lambda: equal(_overlap(made.locator(ann).first.bounding_box(), over.bounding_box()), True))
    # open for writing (its editor is drawn in it) before typing: a double click just after the drop can come before
    # the box is ready, and the words then go nowhere (CI, 2026-12-06)
    editor = over.locator("[contenteditable]")

    def open_it() -> None:
        if not editor.count():
            over.dblclick()
        try:
            editor.first.wait_for(timeout=3000)
        except PlaywrightTimeout as late:
            raise AssertionError("the text box did not open for writing") from late

    eventually(open_it)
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
    every = page.locator(SLIDE_OBJECTS)
    texts = steady(world.ann, lambda: every.evaluate_all("els => els.map(e => [e.dataset.id, e.innerText])"))
    equal([object_id for object_id, text in texts if words in text], [scene.over])
