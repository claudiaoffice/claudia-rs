"""Three overlapping shapes on a slide of creates, as the stack-order and the groups scenarios both start: brought in as
a presentation file, as a person would bring one, and read from what a person sees. Not a test file.

The shapes are rectangles of 3 by 2 inches, given back to front, each with its name as its words. The back one lies at
(1, 2), the middle one at (2, 2.5) and the front one at (3, 3), so all three overlap at (3..4, 3..4), and each has a
corner nothing else covers: the back one its top left, the middle one its top right, the front one its bottom right. A
press there reaches that shape whatever lies in front of the others.
"""

from __future__ import annotations

import io
import re
from pathlib import Path

from conftest import Person, eventually
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE
from pptx.util import Inches
from things import OBJECTS

ENTRIES = "ol.log > li.entry"
#: Where the shapes lie, in inches, back to front: (left, top).
PLACES = ((1, 2), (2, 2.5), (3, 3))  # low enough that a group of them can turn without being moved onto the slide
#: The corner of each that nothing else covers, back to front.
OWN_CORNERS = (("left", "top"), ("right", "top"), ("right", "bottom"))
SLIDE_NS = "{http://schemas.openxmlformats.org/presentationml/2006/main}"
#: Screen pixels from a corner to the spot pressed: past the handles of a selected object.
INSET = 18


class Shapes:
    """The three shapes of a scenario, by name, and where a press reaches each."""

    def __init__(self, back_to_front: list[str]):
        self.names = back_to_front
        self.corner = dict(zip(back_to_front, OWN_CORNERS, strict=True))

    def file(self, slide_name: str) -> bytes:
        """A presentation of one slide called ``slide_name`` with the three rectangles, back to front."""
        presentation = Presentation()
        slide = presentation.slides.add_slide(presentation.slide_layouts[6])
        slide._element.find(f"{SLIDE_NS}cSld").set("name", slide_name)  # noqa: SLF001 (python-pptx has no setter)
        for name, (left, top) in zip(self.names, PLACES, strict=True):
            shape = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(left), Inches(top), Inches(3), Inches(2))
            shape.name = name
            shape.text_frame.text = name
        out = io.BytesIO()
        presentation.save(out)
        return out.getvalue()

    def bring_in(self, person: Person, slide_name: str, folder: Path) -> None:
        """Give the file to the Open page and open it as ``person``'s new document."""
        target = folder / "shapes.pptx"
        target.write_bytes(self.file(slide_name))
        person.page.goto(person.url + "/" + person.query, wait_until="domcontentloaded")
        person.page.set_input_files("input[type=file]", str(target))
        person.page.locator("input[name=import-name]").wait_for(timeout=20000)
        person.finish_import()
        person.wait_until_open(timeout=30000)
        eventually(lambda: equal(front_first(person), self.names[::-1]))

    def own_spot(self, person: Person, name: str, shape=None) -> tuple[float, float]:
        """A point of the page in the corner of ``name`` that nothing else covers, far enough in that the handles of a
        selected object are not there; ``shape`` is the drawn object when several have its words (a pasted copy)."""
        box = (shape or shape_of(person, name)).bounding_box()
        assert box, f"{name} is not on the slide"
        across, down = self.corner[name]
        # spots that stay on the shape when it is turned: the back one's own left part (from x 1 to 2), and the
        # front one's centre, which nothing covers
        if (across, down) == ("left", "top"):
            return box["x"] + box["width"] / 6, box["y"] + box["height"] / 2
        if (across, down) == ("right", "bottom"):
            return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        x = box["x"] + (INSET if across == "left" else box["width"] - INSET)
        y = box["y"] + (INSET if down == "top" else box["height"] - INSET)
        return x, y

    def lone_spot(self, person: Person, name: str) -> tuple[float, float]:
        """A point in the own corner of ``name``, under which nothing else lies: a right press there finds it alone."""
        box = shape_of(person, name).bounding_box()
        assert box, f"{name} is not on the slide"
        across, down = self.corner[name]
        x = box["x"] + (INSET if across == "left" else box["width"] - INSET)
        y = box["y"] + (INSET if down == "top" else box["height"] - INSET)
        return x, y

    def press_on(self, person: Person, name: str, *, button: str = "left", shift: bool = False) -> None:
        """Press on the corner of ``name`` that nothing else covers."""
        x, y = self.own_spot(person, name)
        box = shape_of(person, name).bounding_box()
        assert box
        position = {"x": x - box["x"], "y": y - box["y"]}
        shape_of(person, name).click(position=position, button=button, modifiers=["Shift"] if shift else None)

    @staticmethod
    def let_go(person: Person) -> None:
        """Select nothing: a press on the slide where nothing lies, its bottom right corner."""
        slide = person.page.locator("[data-testid=slide]").bounding_box()
        assert slide
        person.page.mouse.click(slide["x"] + slide["width"] - 10, slide["y"] + slide["height"] - 10)

    def select_group(self, person: Person, member: str) -> None:
        """Select the group ``member`` is drawn in, by a press on ``member`` (D1749)."""
        self.let_go(person)
        self.press_on(person, member)
        group = shape_of(person, member).get_attribute("data-group")
        frame = person.page.locator("[data-testid=selected-frame]")
        eventually(lambda: equal(frame.first.get_attribute("data-id") if frame.count() else None, group))

    def select(self, person: Person, name: str) -> None:
        """Select ``name`` alone."""
        self.let_go(person)
        self.press_on(person, name)
        eventually(lambda: equal(selected(person), [name]))


def shape_of(person: Person, name: str):
    return person.page.locator(OBJECTS["creates"]).filter(has_text=re.compile(f"^{re.escape(name)}$"))


def front_first(person: Person) -> list[str]:
    """The words of the slide's objects in the order the page lists them, which is the order a screen reader reads
    them in: front first (D1740, UX-115). ``seen_on_top`` checks that they are painted so."""
    return person.page.eval_on_selector_all(
        OBJECTS["creates"], "els => els.map(e => e.querySelector('.words')?.textContent.trim() ?? '')"
    )


def selected(person: Person) -> list[str]:
    """The words of the objects shown as selected, front first."""
    painted = person.page.eval_on_selector_all(
        OBJECTS["creates"],
        "els => els.map(e => [e.querySelector('.words')?.textContent.trim() ?? '', e.classList.contains('selected')])",
    )
    return [words for words, chosen in painted if chosen]


def seen_on_top(person: Person) -> str:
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


def history(person: Person) -> list[str]:
    return person.page.eval_on_selector_all(ENTRIES, "els => els.map(e => e.innerText.replace(/\\s+/g, ' ').trim())")


def notices(person: Person) -> list[str]:
    """Every notice the page has shown, and the ones it shows now: a notice that comes while another is shown takes its
    box, which the page's list of notices (conftest) has counted already (PROC-76)."""
    return person.notices() + person.page.locator(".toast").all_inner_texts()


def equal(got, want, *, within: bool = False) -> None:
    assert (want in got) if within else (got == want), f"{got!r}, not {want!r}"
