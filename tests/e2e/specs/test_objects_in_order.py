"""Objects that overlap in a text lie in the order of the text's one object stack: the steps of
``claudiaoffice-log/specs/composes/objects-in-order.feature`` (CODE-136, D1740, D1754).

Which object lies on top is read from what a person sees: at the middle of where the two overlap, the page shows the
one in front. A new object in a text has the words go above and below it; each is set to lie over the text (Format ▸
Wrap Text, Ctrl+Alt+R, until it is "over"), so the paragraphs close up and the text box of the first paragraph comes
to lie over the picture of the second.
"""

from __future__ import annotations

from pathlib import Path

from conftest import eventually, steady
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/composes/objects-in-order.feature")

PARAGRAPHS = "[data-testid=text] [data-paragraph]"
LAYER_OBJECT = "[data-testid=object-layer] [data-object]"
SELECTED = "[data-object].selected"
OTHER_WRAPS = ("Around the object", "Above and below the object", "Behind the text")  # how a label names a wrap
PICTURE = Path(__file__).parents[3] / "layout" / "tests" / "images" / "rgb.png"


def _at_start_of(world, n: int) -> None:
    """Put the caret at the start of paragraph ``n`` (1 is the first), and wait until the page has it there: Firefox
    takes in a caret move a moment later, and an insert made before then lands where the caret was. Nothing is held
    first, as a click on the text while an object is held only lets the object go."""
    page = world.ann.page
    page.keyboard.press("Escape")
    paragraph = page.locator(PARAGRAPHS).nth(n - 1)
    box = paragraph.bounding_box()
    assert box
    paragraph.click(position={"x": 2, "y": box["height"] / 2})
    page.keyboard.press("Home")
    words = paragraph.inner_text().strip()
    eventually(lambda: _equal(world.ann.caret(), (words, 0)))


def _objects(page) -> dict[str, str]:
    """The kinds of the objects on the page by id: ``{"o1": "image", ...}``."""
    return page.evaluate(
        """sel => Object.fromEntries([...document.querySelectorAll(sel)].map(e =>
            [e.dataset.object, [...e.classList].find(c => c.startsWith('kind-'))?.slice(5) ?? '']))""",
        LAYER_OBJECT,
    )


def _on_top(page) -> str:
    """The kind of the object a person sees at the middle of where the picture and the text box overlap; if they do
    not, where each is and where the paragraphs are."""
    return page.evaluate(
        """sel => {
            const all = [...document.querySelectorAll(sel)]
            const of = kind => all.find(e => e.classList.contains('kind-' + kind)).getBoundingClientRect()
            const a = of('image'), b = of('text')
            const left = Math.max(a.left, b.left), right = Math.min(a.right, b.right)
            const top = Math.max(a.top, b.top), bottom = Math.min(a.bottom, b.bottom)
            const at = r => [r.left, r.top, r.width, r.height].map(Math.round).join(',')
            const lines = [...document.querySelectorAll('[data-testid=text] [data-paragraph]')]
                .map(p => `${at(p.getBoundingClientRect())} "${p.textContent.trim()}"`).join('; ')
            if (left >= right || top >= bottom)
                return `they do not overlap: picture ${at(a)}, text box ${at(b)}; the paragraphs ${lines}`
            const hit = document.elementFromPoint((left + right) / 2, (top + bottom) / 2)?.closest('[data-object]')
            return [...(hit?.classList ?? [])].find(c => c.startsWith('kind-'))?.slice(5) ?? 'nothing'
        }""",
        LAYER_OBJECT,
    )


def _lie_over_the_text(page) -> None:
    """Cycle the selected object's wrap until it lies over the text: its label then names no other wrap."""
    for _ in range(len(OTHER_WRAPS) + 1):
        label = page.locator(SELECTED).get_attribute("aria-label") or ""
        if not any(wrap in label for wrap in OTHER_WRAPS):
            return
        page.keyboard.press("Control+Alt+r")
        eventually(lambda label=label: _differs(page.locator(SELECTED).get_attribute("aria-label") or "", label))
    raise AssertionError("the object never came to lie over the text")


def _differs(got, was) -> None:
    assert got != was, f"still {was!r}"


def _both_shown(page) -> None:
    eventually(lambda: _equal(sorted(_objects(page).values()), ["image", "text"]))


def _equal(got, want) -> None:
    assert got == want, f"{got!r} != {want!r}"


@given(parsers.parse('a new composes text "{name}" in which I am Ann, an owner, with two paragraphs'))
def _new_text(world, name):  # noqa: ARG001 - every scenario gets a document of its own
    world.join("Ann").create()
    page = world.ann.page
    page.click("[data-testid=text]")
    page.keyboard.type("The first paragraph.")
    page.keyboard.press("Enter")
    page.keyboard.type("The second paragraph.")
    eventually(lambda: _equal(page.locator(PARAGRAPHS).count(), 2))


def _insert_picture(world, n: int) -> None:
    page = world.ann.page
    _at_start_of(world, n)
    world.ann.menu("Insert", "Image…")
    page.set_input_files("input[type=file]", str(PICTURE))
    page.get_by_label("Description (read aloud to someone who cannot see it)").fill("A coloured square")
    page.get_by_role("button", name="Insert", exact=True).click()
    eventually(lambda: _equal("image" in _objects(page).values(), True))
    page.locator("[data-object].kind-image").click()
    eventually(lambda: _equal(page.locator(f"{SELECTED}.kind-image").count(), 1))
    _lie_over_the_text(page)
    page.keyboard.press("Escape")


def _insert_text_box(world, n: int) -> None:
    page = world.ann.page
    _at_start_of(world, n)
    world.ann.menu("Insert", "Text Box")
    eventually(lambda: _equal(page.locator(f"{SELECTED}.kind-text").count(), 1))
    page.keyboard.press("Escape")  # a new text box lets go of the keyboard and goes back to the words (UX-104)
    page.locator("[data-object].kind-text").click()
    eventually(lambda: _equal(page.locator(f"{SELECTED}.kind-text").count(), 1))
    _lie_over_the_text(page)
    steady(world.ann, lambda: _objects(page))


@given("I insert a picture in the second paragraph")
def _picture_second(world):
    _insert_picture(world, 2)


@given("I insert a text box over it in the first paragraph")
def _box_first(world):
    _insert_text_box(world, 1)


@given("I insert a picture in the second paragraph and a text box over it in the first paragraph")
def _both(world):
    _insert_picture(world, 2)
    _insert_text_box(world, 1)


@then("the text box is drawn over the picture")
@then("the text box is still drawn over the picture")
def _box_on_top(world):
    _drawn_over(world.ann.page)


@when("I reload the page")
def _reload(world):
    world.ann.reopen()
    _both_shown(world.ann.page)


@when(parsers.parse('Ben, an editor, opens "{name}"'))
def _ben_opens(world, name):  # noqa: ARG001 - Ben joins the scenario's own document
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    _both_shown(ben.page)


@then("Ben sees the text box drawn over the picture")
def _ben_sees(world):
    _drawn_over(world.people["Ben"].page)


def _drawn_over(page) -> None:
    """The text box is drawn over the picture once the page has laid the words out: after a reload the objects are
    there before the paragraphs have closed up under them (Firefox)."""
    _both_shown(page)
    eventually(lambda: _equal(_on_top(page), "text"))


# ------------------------------------------------------------------------------------- Select next object (D1740)
KINDS = {"the text box": "text", "the picture": "image"}


@given("nothing is selected")
def _nothing_selected(world):
    page = world.ann.page
    page.keyboard.press("Escape")  # Esc lets go of the object and goes back to the words (UX-104)
    eventually(lambda: _equal(page.locator(SELECTED).count(), 0))


@when("I choose Edit ▸ Select next object")
@when("I choose it once more")
def _select_next(world):
    world.ann.menu("Edit", "Select Next Object")


@then(parsers.parse('{what} is selected, and the status line says "{words}"'))
def _selected_and_said(world, what, words):
    page = world.ann.page
    eventually(lambda: _equal(page.locator(f"{SELECTED}.kind-{KINDS[what]}").count(), 1))
    eventually(lambda: _equal(page.locator("[data-testid=object-place]").inner_text().strip(), words))
