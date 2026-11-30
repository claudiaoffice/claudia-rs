"""A turned object looks the same on screen, in the print preview and in the PDF, in every app: the steps of
``claudiaoffice-log/specs/objects/turning-drawn.feature`` (E10.31; UX-51, CODE-115 to CODE-118; D1700 to D1708).

How "the same" is measured (the feature's header): by the four corners of the turned frame, within 2 pt on the page.

* **On screen** an object's frame is read from its element (its place and size before the turn, and the turn), in the
  units of its document: slide units in creates, pixels of the page in composes' Page view, pixels from A1 in computes.
* **In the preview** every object is a group of the page's drawing: its frame is the rectangle it is cut at (a text
  box, a picture, a container) or its outline (a shape). The drawing's own transforms carry both the screen's frame
  and the preview's into the page's points, so they are compared there.
* **In the PDF** the page is rasterised (``pdftoppm``, 1 px a point) and compared with the preview's page drawn the same
  size: the ink of the two must cover the same pixels round the object.

A step that has no code yet skips its scenario with its words (``conftest.py``).
"""

from __future__ import annotations

import io
import json
import math
import re
import shutil
import subprocess
import tempfile
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path

import pytest
from conftest import Person, World, _web_server, eventually, steady
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/objects/turning-drawn.feature")

TOLERANCE_PT = 2.0
PRINT_PAGES = "[data-testid=print-pages] .page svg"
OBJECTS = {
    "composes": "[data-testid^=object-layer] .object[data-object]",
    "computes": ".viewport .object[data-object]",
    "creates": "[data-testid=slide] .obj",
}
HISTORY = "ol.log > li.entry"
#: The words of the paragraphs of a text, one word to a paragraph, so that the words on a page say their paragraph.
NAMES = ("Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot")
#: The row numbers' width and the column letters' height of a sheet on screen (SheetGrid.vue), and a row's height.
SHEET_HEADERS = (52, 26)
ROW_PX = 26
#: The beginnings of the notes about objects (a note about hyphenation, say, is about the text, not about them).
OBJECT_NOTES = ("An object cannot be printed", "A picture is printed without")
KINDS = {"text box": "text", "shape": "shape", "picture": "image", "container": "container", "rectangle": "shape"}


#: The fonts a LaTeX container is set in: the starter fonts have none, so they are taken from this computer's TeX.
LATIN_MODERN = (
    "lmroman10-regular.otf",
    "lmroman10-italic.otf",
    "lmroman10-bold.otf",
    "lmroman10-bolditalic.otf",
    "latinmodern-math.otf",
)


def latin_modern(folder: Path) -> list[str]:
    """`--fonts` with a collection of Latin Modern from this computer's TeX, or nothing when it has none."""
    if not shutil.which("kpsewhich"):
        return []
    found = subprocess.run(["kpsewhich", *LATIN_MODERN], capture_output=True, text=True, check=False).stdout.split()
    if len(found) != len(LATIN_MODERN):
        return []
    for font in found:
        shutil.copy(font, folder / Path(font).name)
    collection = {"format": 1, "name": "Latin Modern", "licence": "GUST-Font-License", "redistributable": True}
    (folder / "collection.json").write_text(json.dumps({**collection, "source": "TeX", "version": "local"}))
    return ["--fonts", str(folder)]


@pytest.fixture(scope="module")
def suite(tmp_path_factory) -> Iterator[str]:
    """A server of all three apps, as conftest's, given Latin Modern when this computer's TeX has it, so that a LaTeX
    container can be drawn; without it the scenarios that draw one skip with the server's words."""
    yield from _web_server(*latin_modern(tmp_path_factory.mktemp("latin-modern")))


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


@dataclass
class Scene:
    """What a scenario remembers between its steps."""

    kind: str = ""  # the kind of object it is about: text, shape, image, container
    turn: int = 0
    screen: list[dict] = field(default_factory=list)  # the objects as the screen showed them before printing
    printed: list[list[dict]] = field(default_factory=list)  # per page: what the preview drew
    notes: list[str] = field(default_factory=list)
    pdf: Path | None = None
    history: int = 0
    source: str = ""
    picture: str = ""  # what the container showed before its source was changed


@pytest.fixture
def scene() -> Scene:
    return Scene()


# ============================================================================================== doing things
def make(world: World, app: str) -> Person:
    ann = world.join("Ann", app)
    ann.create()
    return ann


def write_text(person: Person, paragraphs: int = 3, words: int = 45) -> None:
    """A text of `paragraphs` paragraphs of `words` words each (45: about four lines), every one of its own word
    (NAMES)."""
    page = person.page
    page.click("[data-testid=text]")
    for i in range(paragraphs):
        page.keyboard.type(" ".join([NAMES[i]] * words))
        if i < paragraphs - 1:
            page.keyboard.press("Enter")
    eventually(lambda: _equal(len(person.paragraphs()), paragraphs), 20, page=page)
    eventually(lambda: _equal(person.paragraphs()[-1].count(NAMES[paragraphs - 1]), words), 20, page=page)


def at_paragraph(person: Person, n: int) -> None:
    """The caret at the start of paragraph `n` (from 1)."""
    person.page.locator("[data-testid=text] [data-paragraph]").nth(n - 1).click(position={"x": 3, "y": 5})
    person.page.keyboard.press("Home")


def ids(person: Person) -> list[str]:
    attr = "data-id" if person.app == "creates" else "data-object"
    return person.page.eval_on_selector_all(OBJECTS[person.app], f"els => els.map(e => e.getAttribute('{attr}'))")


def object_locator(person: Person, object_id: str):
    attr = "data-id" if person.app == "creates" else "data-object"
    return person.page.locator(f'{OBJECTS[person.app]}[{attr}="{object_id}"]')


def png(width: int, height: int) -> bytes:
    """A gradient whose four corners are strong colours: red to the right, green downwards, blue throughout."""
    import struct
    import zlib

    rows = b"".join(
        b"\x00" + b"".join(bytes((255 * x // width, 255 * y // height, 160)) for x in range(width))
        for y in range(height)
    )

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def insert(person: Person, kind: str, size: tuple[int, int] = (200, 100)) -> str:
    """Insert an object of `kind` where the caret (composes) or the selected cell (computes) is; its id."""
    before = ids(person)
    page = person.page
    if kind == "text":
        person.menu("Insert", "Text Box")
    elif kind == "shape":
        person.menu("Insert", "Shape", "Rectangle")
    elif kind == "image":
        person.menu("Insert", "Image…")
        page.set_input_files(
            ".modal input[type=file]", files=[{"name": "gradient.png", "mimeType": "image/png", "buffer": png(*size)}]
        )
        page.wait_for_selector(".modal .preview img")
        page.fill('.modal input[maxlength="300"]', "a gradient")
        page.click(".modal button[type=submit]")
    elif kind == "container":
        page.click('.menus .title:text-is("Insert")')
        container, latex = person.menu_item("Container"), person.menu_item("LaTeX")
        if container.count():
            container.hover()
        if not latex.count() or latex.is_disabled():
            page.keyboard.press("Escape")
            pytest.skip("this server cannot make a LaTeX container (no XeLaTeX)")
        latex.click()
    eventually(lambda: _true(len(ids(person)) > len(before), "the new object is not on the page"), 15, page=page)
    return next(i for i in ids(person) if i not in before)


def draw_container(person: Person, object_id: str, source: str = r"\int_0^1 x^2\,dx = \frac{1}{3}") -> None:
    """Write a container's source and draw it; until its drawing is shown."""
    page = person.page
    editor = page.locator("[data-testid=container-editor] textarea")
    if not editor.count():
        object_locator(person, object_id).dblclick()
    editor.wait_for(timeout=8000)
    editor.fill(source)
    page.keyboard.press("Control+Enter")
    editor.wait_for(state="detached", timeout=8000)

    def drawn() -> None:
        said = object_locator(person, object_id).inner_text()
        if re.search(r"Could not draw it|has no tool set up", said):
            pytest.skip(f"this server cannot draw LaTeX here: {said.strip()[:200]}")
        _true(bool(drawing_of(person, object_id)), f"the container shows no drawing: {said.strip()[:200]!r}")

    eventually(drawn, 60, page=page)


def drawing_of(person: Person, object_id: str) -> str:
    return object_locator(person, object_id).evaluate("e => e.querySelector('img')?.getAttribute('src') ?? ''")


def leave_container_empty(person: Person) -> None:
    editor = person.page.locator("[data-testid=container-editor] textarea")
    if editor.count():
        person.page.keyboard.press("Escape")
        editor.wait_for(state="detached", timeout=8000)


def write_words(person: Person, object_id: str, words: str) -> None:
    """Edit text in the object's menu, the words typed, Enter."""
    obj = object_locator(person, object_id)
    obj.click(button="right")
    person.page.get_by_role("menuitem", name=re.compile(r"^Edit text", re.I)).click()
    editor = obj.locator("[role=textbox]")
    editor.wait_for(timeout=8000)
    person.page.keyboard.type(words)
    person.page.keyboard.press("Enter")
    editor.wait_for(state="detached", timeout=8000)


def turn(person: Person, object_id: str, degrees: int) -> None:
    """Rotate by… in the object's menu."""
    obj = object_locator(person, object_id)
    obj.click(button="right")
    person.page.get_by_role("menuitem", name=re.compile(r"^Rotate by…", re.I)).click()
    person.page.wait_for_selector("form.rotate input[type=text]")
    person.page.fill("form.rotate input[type=text]", str(degrees))
    person.page.keyboard.press("Enter")
    wanted = f"rotate({degrees % 360}deg)" if degrees % 360 else None
    eventually(
        lambda: _true(
            (obj.get_attribute("style") or "").find(wanted) >= 0
            if wanted
            else "rotate(" not in (obj.get_attribute("style") or ""),
            f"not turned by {degrees}°",
        ),
        10,
        page=person.page,
    )
    person.page.keyboard.press("Escape")


_WRAP_NOW = """(id) => {
  const o = document.querySelector(`[data-object="${id}"]`)
  if (o?.closest('[data-testid=object-layer-behind]')) return 'behind'
  const f = document.querySelector(`[data-wrap-float][data-for="${id}"]`)
  if (!f || getComputedStyle(f).display === 'none') return 'over'
  const p = f.closest('[data-paragraph]')
  return f.getBoundingClientRect().width >= p.getBoundingClientRect().width - 2 ? 'above-below' : 'around'
}"""


def set_wrap(person: Person, object_id: str, wrap: str) -> None:
    """Format ▸ Wrap Text's key until the object's words go `wrap` (it goes round the four, D1064), as the page shows
    it: behind the words, taking no room, or taking all of the width or one side."""
    object_locator(person, object_id).click()  # the key works on the selected object
    for _ in range(4):
        now = person.page.evaluate(_WRAP_NOW, object_id)
        if now == wrap:
            return
        person.page.keyboard.press("Control+Alt+r")
        eventually(
            lambda now=now: _true(person.page.evaluate(_WRAP_NOW, object_id) != now, "the wrap did not change"),
            10,
            page=person.page,
        )
    _equal(person.page.evaluate(_WRAP_NOW, object_id), wrap)


def let_go(person: Person) -> None:
    person.page.keyboard.press("Escape")
    person.page.mouse.click(5, 895)
    steady(person, lambda: screen_objects(person))


def page_view(person: Person, on: bool) -> None:
    if person.app != "composes":
        return
    person.page.click(f'button:text-is("{"Page" if on else "Flow"}")')
    steady(person, lambda: person.page.evaluate("document.querySelector('.sheet')?.getBoundingClientRect().width"))
    steady(person, lambda: screen_objects(person))


# ============================================================================================== reading the screen
_SCREEN = """([selector, app, headers]) => {
  const turnOf = (e) => {
    const m = /rotate\\((-?[\\d.]+)deg\\)/.exec(e.getAttribute('style') || '')
    return m ? Number(m[1]) : 0
  }
  const css = (e, name) => parseFloat(e.style[name])
  let scale = 1, dx = 0, dy = 0
  if (app === 'creates') scale = document.querySelector('[data-testid=slide]').offsetWidth / 1600
  if (app === 'computes') { dx = headers[0]; dy = headers[1] }
  return [...document.querySelectorAll(selector)].map((e) => ({
    id: e.getAttribute('data-object') || e.getAttribute('data-id'),
    frame: [(css(e, 'left') - dx) / scale, (css(e, 'top') - dy) / scale,
            css(e, 'width') / scale, css(e, 'height') / scale],
    turn: turnOf(e),
    box: (() => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height] })(),
  }))
}"""


def screen_objects(person: Person) -> list[dict]:
    """Every object on screen: its frame in its document's units (pixels: slide units, the page, the sheet from A1),
    its turn, and the box that holds it turned, on the screen."""
    return person.page.evaluate(_SCREEN, [OBJECTS[person.app], person.app, list(SHEET_HEADERS)])


def corners(frame: list[float], degrees: float) -> list[tuple[float, float]]:
    """The four corners of a frame turned about its centre: top left, top right, bottom right, bottom left."""
    x, y, w, h = frame
    cx, cy = x + w / 2, y + h / 2
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return [
        (cx + (px - cx) * c - (py - cy) * s, cy + (px - cx) * s + (py - cy) * c)
        for px, py in ((x, y), (x + w, y), (x + w, y + h), (x, y + h))
    ]


def apply(m: list[float], p: tuple[float, float]) -> tuple[float, float]:
    a, b, c, d, e, f = m
    return (a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f)


# ============================================================================================== reading the preview
_PRINTED = """(selector) => [...document.querySelectorAll(selector)].map((svg) => {
  const toPage = (e) => {
    const m = svg.getScreenCTM().inverse().multiply(e.getScreenCTM())
    return [m.a, m.b, m.c, m.d, m.e, m.f]
  }
  const at = (m, x, y) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]]
  const turnOf = (g) => {
    const m = /^rotate\\((-?[\\d.]+)/.exec(g?.getAttribute?.('transform') || '')
    return m ? Number(m[1]) : null
  }
  const cutAt = (g) => {
    const id = /url\\(#([^)]+)\\)/.exec(g?.getAttribute?.('clip-path') || '')?.[1]
    return id ? svg.querySelector(`clipPath[id="${id}"] > rect`) : null
  }
  const out = []
  const add = (e, x, y, w, h, kind) => {
    const m = toPage(e)
    // the space of the document the object stands in: above the groups that turn it and cut it
    let up = e.parentElement, turn = 0
    while (up && up !== svg && (turnOf(up) !== null || cutAt(up))) {
      if (turnOf(up) !== null) turn = turnOf(up)
      up = up.parentElement
    }
    const corners = [at(m, x, y), at(m, x + w, y), at(m, x + w, y + h), at(m, x, y + h)]
    out.push({ kind, corners, toPage: toPage(up), turn: ((turn % 360) + 360) % 360 })
  }
  for (const g of svg.querySelectorAll('g[clip-path]')) {
    const rect = cutAt(g)
    const n = (name) => Number(rect?.getAttribute(name))
    if (rect) add(g, n('x'), n('y'), n('width'), n('height'), 'clip')
  }
  for (const p of svg.querySelectorAll('path')) {
    if (p.closest('defs')) continue
    const b = p.getBBox()
    if (b.width > 2 && b.height > 2) add(p, b.x, b.y, b.width, b.height, 'path')
  }
  return out
})"""


def printed_objects(person: Person) -> list[list[dict]]:
    """Per page of the preview: the rectangles objects are cut at and every outline drawn, with their corners on the
    page (points), the map from the space of the document they stand in to the page, and their turn."""
    return person.page.evaluate(_PRINTED, PRINT_PAGES)


def open_print(person: Person, scene: Scene) -> None:
    """Measure the screen (composes: in Page view), then File ▸ Print… and what its pages show once they are still."""
    page_view(person, True)
    scene.screen = screen_objects(person)
    person.menu("File", "Print…")
    person.page.wait_for_selector(PRINT_PAGES, timeout=30000)
    scene.printed = steady(person, lambda: printed_objects(person))
    scene.notes = person.page.eval_on_selector_all(
        "[data-testid=print-note]",
        "els => els.map(e => e.textContent.replace(/^\\s*ⓘ/, '').replace(/\\s+/g, ' ').trim())",
    )


def pt(person: Person, value: float) -> float:
    """A length of the document's units on screen in points of its own space (CSS pixels are ¾ of a point)."""
    return value * 0.75


def match(person: Person, scene: Scene, screen: dict) -> tuple[int, dict, float] | None:
    """The page and the drawing of the preview that stand where `screen` does, and how far apart their corners are
    at most (points); `None` when nothing is drawn within twice the tolerance."""
    frame = [pt(person, v) for v in screen["frame"]]
    best = None
    for index, drawn in enumerate(scene.printed):
        for item in drawn:
            if item["turn"] != screen["turn"] % 360:
                continue
            seen = [apply(item["toPage"], p) for p in corners(frame, screen["turn"])]
            apart = max(math.dist(a, b) for a, b in zip(seen, item["corners"], strict=True))
            if best is None or apart < best[2]:
                best = (index, item, apart)
    return best if best and best[2] <= 2 * TOLERANCE_PT else None


def nearest(person: Person, scene: Scene, screen: dict) -> str:
    """What the preview draws nearest to an object of the screen, for a message."""
    frame = [pt(person, v) for v in screen["frame"]]
    found = []
    for drawn in scene.printed:
        for item in drawn:
            seen = [apply(item["toPage"], p) for p in corners(frame, screen["turn"])]
            found.append(
                (
                    max(math.dist(a, b) for a, b in zip(seen, item["corners"], strict=True)),
                    item["kind"],
                    item["turn"],
                    seen[0],
                    item["corners"][0],
                )
            )
    return f"screen {screen}; nearest {sorted(found)[:3]}"


def the_object(screen: list[dict]) -> dict:
    """The object of the scenario on screen: the turned one, or else the last."""
    turned = [o for o in screen if o["turn"]] or screen
    assert turned, "there is no object on the screen"
    return turned[-1]


# ============================================================================================== the PDF
def pdf_of(person: Person, scene: Scene) -> Path:
    if scene.pdf is None:
        if not shutil.which("pdftoppm"):
            pytest.skip("pdftoppm (poppler-utils) is not installed: the PDF cannot be looked at")
        with person.page.expect_download() as got:
            person.page.click("[data-testid=print-download]")
        target = Path(tempfile.mkdtemp(prefix="turning-drawn-")) / "printed.pdf"
        got.value.save_as(str(target))
        scene.pdf = target
    return scene.pdf


def pdf_page(person: Person, scene: Scene, index: int):
    """A page of the PDF, a pixel a point."""
    from PIL import Image

    pdf = pdf_of(person, scene)
    out = pdf.with_name(f"page-{index}")
    subprocess.run(
        ["pdftoppm", "-r", "72", "-f", str(index + 1), "-l", str(index + 1), "-png", "-singlefile", str(pdf), str(out)],
        check=True,
    )
    return Image.open(out.with_suffix(".png")).convert("RGB")


_RASTER = """([selector, index]) => {
  const svg = document.querySelectorAll(selector)[index]
  const vb = svg.viewBox.baseVal
  const copy = svg.cloneNode(true)
  copy.setAttribute('width', vb.width); copy.setAttribute('height', vb.height)
  const host = document.createElement('div')
  host.id = 'turning-drawn-raster'
  host.style.cssText = `position:fixed;left:0;top:0;width:${vb.width}px;height:${vb.height}px;background:#fff;`
    + 'z-index:2147483647'
  host.appendChild(copy)
  document.body.appendChild(host)
}"""


def preview_page(person: Person, index: int):
    """A page of the preview drawn a pixel a point, as the PDF's is."""
    from PIL import Image

    page = person.page
    page.evaluate(_RASTER, [PRINT_PAGES, index])
    try:
        shot = page.locator("#turning-drawn-raster").screenshot()
    finally:
        page.evaluate("document.getElementById('turning-drawn-raster')?.remove()")
    return Image.open(io.BytesIO(shot)).convert("RGB")


#: How coarse the ink of two drawings is compared, in points: letters and thin strokes are smoothed a little
#: differently by the PDF's rasteriser and the browser; a cell of one drawing is matched by an inked cell of the other
#: next to it, so a drawing more than a cell (and the corners' 2 pt) out of place does not match.
CELL = 2


def ink(image, box: tuple[float, float, float, float]) -> set[tuple[int, int]]:
    """The cells of `CELL` points in `box` (left, top, right, bottom, points) that something is drawn on."""
    w, h = image.size
    left, top, right, bottom = (
        max(0, int(box[0])),
        max(0, int(box[1])),
        min(w, math.ceil(box[2])),
        min(h, math.ceil(box[3])),
    )
    px = image.load()
    return {(x // CELL, y // CELL) for y in range(top, bottom) for x in range(left, right) if sum(px[x, y]) < 3 * 220}


def colourful(image, near: tuple[float, float, float, float]) -> tuple[int, int, int, int] | None:
    """The box (left, top, right, bottom) of the strongly coloured pixels within 20 points of `near`: the gradient
    picture's."""
    w, h = image.size
    px = image.load()
    xs, ys = [], []
    for y in range(max(0, int(near[1]) - 20), min(h, int(near[3]) + 20)):
        for x in range(max(0, int(near[0]) - 20), min(w, int(near[2]) + 20)):
            r, g, b = px[x, y]
            if max(r, g, b) - min(r, g, b) > 80:
                xs.append(x)
                ys.append(y)
    return (min(xs), min(ys), max(xs) + 1, max(ys) + 1) if xs else None


def box_of(points: list[tuple[float, float]], grow: float = 0) -> tuple[float, float, float, float]:
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    return (min(xs) - grow, min(ys) - grow, max(xs) + grow, max(ys) + grow)


def matched(cells: set[tuple[int, int]], other: set[tuple[int, int]]) -> float:
    """How many of `cells` have an inked cell of `other` on them or next to them."""
    near = {(x + dx, y + dy) for x, y in other for dx in (-1, 0, 1) for dy in (-1, 0, 1)}
    return len(cells & near) / len(cells) if cells else 1.0


def same_ink(person: Person, scene: Scene, index: int, box: tuple[float, float, float, float]) -> None:
    """The PDF has ink where the preview has it, round `box` (points), and nowhere else: the two drawings agree."""
    printed, previewed = ink(pdf_page(person, scene, index), box), ink(preview_page(person, index), box)
    assert printed or previewed, f"nothing is drawn at {box} in the preview or the PDF"
    agree = min(matched(printed, previewed), matched(previewed, printed))
    assert agree >= 0.9, f"the PDF's drawing at {box} is not the preview's: {agree:.0%} of their ink meets"


# ============================================================================================== small checks
def _equal(got, want) -> None:
    assert got == want, f"expected {want!r}, the page shows {got!r}"


def _true(value: bool, message: str) -> None:
    assert value, message


def words_in(person: Person, box: list[float], scope: str = "[data-testid=text]") -> list[str]:
    """The words of the text on screen that run into `box` (left, top, width, height, screen pixels; 1 px of slack)."""
    return person.page.evaluate(
        """([scope, box]) => {
          const [l, t, w, h] = box, hits = []
          for (const seg of document.querySelectorAll(`${scope} [data-seg]`)) {
            const text = seg.firstChild
            if (!text || text.nodeType !== 3) continue
            const re = /\\S+/g
            let m
            while ((m = re.exec(text.data))) {
              const r = document.createRange()
              r.setStart(text, m.index); r.setEnd(text, m.index + m[0].length)
              for (const c of r.getClientRects())
                if (c.left < l + w - 1 && c.right > l + 1 && c.top < t + h - 1 && c.bottom > t + 1) hits.push(m[0])
            }
          }
          return hits }""",
        [scope, box],
    )


def printed_words_in(person: Person, page_index: int, box: tuple[float, float, float, float]) -> list[str]:
    """The words the preview draws on a page that run into `box` (points; 1 pt of slack)."""
    return person.page.evaluate(
        """([selector, index, box]) => {
          const svg = document.querySelectorAll(selector)[index]
          const back = svg.getScreenCTM().inverse()
          const hits = []
          for (const t of svg.querySelectorAll('text')) {
            const r = t.getBoundingClientRect()
            const a = new DOMPoint(r.left, r.top).matrixTransform(back)
            const b = new DOMPoint(r.right, r.bottom).matrixTransform(back)
            if (a.x < box[2] - 1 && b.x > box[0] + 1 && a.y < box[3] - 1 && b.y > box[1] + 1) hits.push(t.textContent)
          }
          return hits }""",
        [PRINT_PAGES, page_index, list(box)],
    )


def pdf_words_in(person: Person, scene: Scene, page_index: int, box: tuple[float, float, float, float]) -> list[str]:
    """The words of a page of the PDF that run into `box` (points; 1 pt of slack), as pdftotext finds them."""
    if not shutil.which("pdftotext"):
        pytest.skip("pdftotext (poppler-utils) is not installed: the PDF's words cannot be read")
    pdf = pdf_of(person, scene)
    html = subprocess.run(
        ["pdftotext", "-bbox", "-f", str(page_index + 1), "-l", str(page_index + 1), str(pdf), "-"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    hits = []
    for x0, y0, x1, y1, word in re.findall(
        r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">([^<]*)</word>', html
    ):
        if float(x0) < box[2] - 1 and float(x1) > box[0] + 1 and float(y0) < box[3] - 1 and float(y1) > box[1] + 1:
            hits.append(word)
    return hits


def history(person: Person) -> int:
    return person.page.locator(HISTORY).count()


# ============================================================================================== Given
APP = r"(?P<app>creates|composes|computes)"
KIND = r"(?P<kind>text box|shape|picture|container)"


def a_turned(world: World, scene: Scene, app: str, kind: str, degrees: int, words: str | None = None) -> Person:
    ann = make(world, app)
    scene.kind, scene.turn = KINDS[kind], degrees
    if app == "composes":
        write_text(ann)
        at_paragraph(ann, 2)
    if app == "computes":
        ann.page.locator(".viewport").click(
            position={"x": SHEET_HEADERS[0] + 96 + 10, "y": SHEET_HEADERS[1] + 4 * ROW_PX + 10}
        )
    made = insert(ann, scene.kind)
    if scene.kind == "container":
        draw_container(ann, made)
    if words is None and scene.kind in ("text", "shape"):
        words = "Turned"  # something to print: an empty box with no border draws nothing
    if words is not None:
        write_words(ann, made, words)
    turn(ann, made, degrees)
    let_go(ann)
    return ann


@given(parsers.re(rf"a {APP} document with a {KIND} turned by (?P<degrees>\d+)°"))
def _a_document_with_a_turned_object(world, scene, app, kind, degrees):
    a_turned(world, scene, app, kind, int(degrees))


@given(
    parsers.re(
        rf'a {APP} document with a (?P<kind>text box|shape) that says "(?P<words>[^"]+)", turned by (?P<degrees>\d+)°'
    )
)
def _a_document_with_words_turned(world, scene, app, kind, words, degrees):
    a_turned(world, scene, app, kind, int(degrees), words)


@given(parsers.re(rf"a {APP} document with a drawn LaTeX container"))
def _a_drawn_container(world, scene, app):
    ann = make(world, app)
    scene.kind = "container"
    if app == "composes":
        write_text(ann)
        at_paragraph(ann, 2)
    draw_container(ann, insert(ann, "container"))
    let_go(ann)


@given(parsers.re(rf"a {APP} document with an empty LaTeX container"))
def _an_empty_container(world, scene, app):
    ann = make(world, app)
    scene.kind = "container"
    if app == "composes":
        write_text(ann)
        at_paragraph(ann, 2)
    insert(ann, "container")
    leave_container_empty(ann)
    let_go(ann)


@given("a creates presentation with a LaTeX container turned by 30°")
def _a_presentation_with_a_turned_container(world, scene):
    a_turned(world, scene, "creates", "container", 30)


WRAPS = {"around the object": "around", "above and below the object": "above-below"}


@given(
    parsers.re(
        r"a text of six paragraphs with a picture 200 by 100 in the third, the words going "
        r"(?P<wrap>around the object|above and below the object)"
    )
)
def _a_picture_in_the_third(world, scene, wrap):
    ann = make(world, "composes")
    scene.kind = "image"
    write_text(ann, 6)
    at_paragraph(ann, 3)
    made = insert(ann, "image", (200, 100))
    set_wrap(ann, made, WRAPS[wrap])
    let_go(ann)


@given("a text with a picture 300 by 100 in the third paragraph, the words going above and below it")
def _a_wide_picture_in_the_third(world, scene):
    ann = make(world, "composes")
    scene.kind = "image"
    write_text(ann, 6)
    at_paragraph(ann, 3)
    insert(ann, "image", (300, 100))
    let_go(ann)


@given("a text with a picture turned by 45° over the text, and one turned by 45° behind it")
def _over_and_behind(world, scene):
    ann = make(world, "composes")
    scene.kind = "image"
    write_text(ann, 6)
    for paragraph, wrap in ((2, "over"), (5, "behind")):
        at_paragraph(ann, paragraph)
        made = insert(ann, "image", (200, 100))
        turn(ann, made, 45)  # first: behind the words it is taken with Ctrl only (D1063)
        set_wrap(ann, made, wrap)
    let_go(ann)


@given(
    "a text of six paragraphs with a text box, a rectangle, a picture and a drawn LaTeX container, "
    "each in its own paragraph"
)
def _four_objects(world, scene):
    ann = make(world, "composes")
    write_text(ann, 6, 8)  # short, so that the text and its objects stay on the first page, the one Page view shows
    for paragraph, kind in ((2, "text"), (3, "shape"), (4, "image"), (5, "container")):
        at_paragraph(ann, paragraph)
        made = insert(ann, kind)
        if kind == "container":
            draw_container(ann, made)
        if kind == "text":
            write_words(ann, made, "Boxed")  # something to print: an empty box with no border draws nothing
        ann.page.keyboard.press("Escape")
    let_go(ann)


@given(parsers.re(r"a sheet with a picture 200 by 100 on B5, turned by (?P<degrees>\d+)°"))
def _a_turned_picture_on_b5(world, scene, degrees):
    a_turned(world, scene, "computes", "picture", int(degrees))


# ============================================================================================== When
@when("I open File ▸ Print…")
def _open_print(world, scene):
    open_print(world.ann, scene)


@when(parsers.re(r"I turn the picture by (?P<degrees>\d+)°"))
def _i_turn_the_picture(world, scene, degrees):
    ann = world.ann
    scene.turn = int(degrees)
    turn(ann, ids(ann)[-1], int(degrees))
    let_go(ann)


@when(parsers.parse('I double-click it and type "{words}"'))
def _double_click_and_type(world, scene, words):
    ann = world.ann
    scene.history = history(ann)
    obj = object_locator(ann, the_object(screen_objects(ann))["id"])
    obj.dblclick()
    obj.locator("[role=textbox]").wait_for(timeout=8000)
    ann.page.keyboard.press("End")
    ann.page.keyboard.type(words)


@when("I press Enter")
def _press_enter(world):
    world.ann.page.keyboard.press("Enter")
    world.ann.page.wait_for_selector(f"{OBJECTS[world.ann.app]} [role=textbox]", state="detached", timeout=8000)


@when("I choose Edit Text in its menu")
def _edit_text(world, scene):
    ann = world.ann
    obj = object_locator(ann, ids(ann)[-1])
    scene.picture = drawing_of(ann, ids(ann)[-1])
    obj.click(button="right")
    ann.page.get_by_role("menuitem", name=re.compile(r"^Edit text", re.I)).click()
    ann.page.locator("[data-testid=container-editor] textarea").wait_for(timeout=8000)


@when("I change the source and accept it")
def _change_the_source(world):
    page = world.ann.page
    editor = page.locator("[data-testid=container-editor] textarea")
    editor.fill(r"e^{i\pi} + 1 = 0")
    page.keyboard.press("Control+Enter")
    editor.wait_for(state="detached", timeout=8000)


# ========================================================================================= Then: on screen and on paper
@then(parsers.re(r"the preview shows the (?P<kind>.+) at the place, the size and the turning angle it has on screen$"))
def _preview_shows_it_as_on_screen(world, scene, kind):
    found = match(world.ann, scene, the_object(scene.screen))
    assert found, (
        f"the preview draws no {kind} where the screen has it, turned by {the_object(scene.screen)['turn']}°: "
        f"{scene.printed}"
    )
    assert found[2] <= TOLERANCE_PT, f"the {kind}'s corners are {found[2]:.1f} pt from where the screen has them"
    assert not [n for n in scene.notes if n.startswith(OBJECT_NOTES)], f"the preview says: {scene.notes}"


def pdf_agrees(person: Person, scene: Scene) -> None:
    index, item, _ = match(person, scene, the_object(scene.screen)) or (None, None, None)
    assert item is not None, "the preview does not draw it"
    same_ink(person, scene, index, box_of(item["corners"], 3))


@then("the PDF shows it the same way")
def _pdf_shows_it(world, scene):
    pdf_agrees(world.ann, scene)


@then("the preview and the PDF show it at the place, the size and the turning angle it has on screen")
def _preview_and_pdf_show_it(world, scene):
    _preview_shows_it_as_on_screen(world, scene, "picture")
    pdf_agrees(world.ann, scene)


@then(
    parsers.re(
        r"on screen, in the preview and in the PDF the words run along the (?P<kind>text box|shape), "
        r"at (?P<degrees>\d+)°"
    )
)
def _words_run_along(world, scene, kind, degrees):
    ann = world.ann
    page_view(ann, True)
    scene.screen = screen_objects(ann)
    # on screen: the words are drawn inside the turned object
    turned_words = ann.page.evaluate(
        """([selector, word]) => [...document.querySelectorAll(selector)]
             .some((o) => /rotate\\(30deg\\)/.test(o.getAttribute('style') || '') && o.textContent.includes(word))""",
        [OBJECTS[ann.app], "Quarterly"],
    )
    assert turned_words, f"the words are not in the turned {kind} on screen"
    open_print(ann, scene)
    # in the preview: the words are drawn in the group turned by the angle
    printed = ann.page.evaluate(
        """([selector, degrees]) => [...document.querySelectorAll(selector + ' g[transform^="rotate("]')]
             .filter((g) => Number(/^rotate\\((-?[\\d.]+)/.exec(g.getAttribute('transform'))[1]) === degrees)
             .map((g) => g.textContent).join(' ')""",
        [PRINT_PAGES, int(degrees)],
    )
    assert "Quarterly" in printed and "figures" in printed, (
        f"the preview does not draw the words turned by {degrees}°: {printed!r}"
    )
    pdf_agrees(ann, scene)


# ============================================================================================== Then: writing in a box
_NET_TURN = """() => {
  let m = new DOMMatrix()
  for (let e = document.activeElement; e && e !== document.documentElement; e = e.parentElement) {
    const t = getComputedStyle(e).transform
    if (t && t !== 'none') m = new DOMMatrix(t).multiply(m)
  }
  return Math.round(Math.atan2(m.b, m.a) * 180 / Math.PI)
}"""


@then(
    parsers.re(
        r"I write in the (?P<kind>text box|shape) where it stands, turned by (?P<degrees>\d+)°, "
        r"with the caret on the turned line"
    )
)
def _writing_turned(world, kind, degrees):
    page = world.ann.page
    assert page.evaluate(f"() => !!document.activeElement?.closest('{OBJECTS[world.ann.app]}')"), (
        f"what I type does not go into the {kind}"
    )
    _equal(page.evaluate(_NET_TURN), int(degrees))
    inside = page.evaluate(
        """(selector) => {
          const s = getSelection(); if (!s.rangeCount) return false
          const c = s.getRangeAt(0).getClientRects()[0] ?? s.getRangeAt(0).getBoundingClientRect()
          const o = document.activeElement.closest(selector).getBoundingClientRect()
          const x = c.left + c.width / 2, y = c.top + c.height / 2
          return c.height > 0 && x >= o.left && x <= o.right && y >= o.top && y <= o.bottom }""",
        OBJECTS[world.ann.app],
    )
    assert inside, "the caret is not on the turned line inside the object"


@then(
    parsers.re(
        r'the (?P<kind>text box|shape) says "(?P<words>[^"]+)" and is still turned by (?P<degrees>\d+)°, '
        r"in one entry of the history"
    )
)
def _says_and_turned(world, scene, kind, words, degrees):
    ann = world.ann

    def check() -> None:
        found = ann.page.evaluate(
            "([selector, words]) => [...document.querySelectorAll(selector)]"
            ".filter((o) => o.textContent.includes(words)).map((o) => o.getAttribute('style'))",
            [OBJECTS[ann.app], words],
        )
        assert found, f'no {kind} says "{words}"'
        assert f"rotate({degrees}deg)" in found[0], f"it is no longer turned by {degrees}°: {found[0]}"
        _equal(history(ann) - scene.history, 1)

    eventually(check, 10, page=ann.page)


@then("its source opens upright in the container's own editor")
def _source_upright(world):
    page = world.ann.page
    assert page.evaluate("() => !!document.activeElement?.closest('[data-testid=container-editor]')"), (
        "the source is not open in the container's editor"
    )
    _equal(page.evaluate(_NET_TURN), 0)


@then(parsers.re(r"the new drawing is shown turned by (?P<degrees>\d+)°"))
def _new_drawing_turned(world, scene, degrees):
    ann = world.ann
    made = ids(ann)[-1]
    eventually(
        lambda: _true(drawing_of(ann, made) not in ("", scene.picture), "the drawing did not change"), 60, page=ann.page
    )
    assert f"rotate({degrees}deg)" in (object_locator(ann, made).get_attribute("style") or ""), (
        "the container is no longer turned"
    )


# ============================================================================================== Then: words give way
def held_box_on_screen(person: Person) -> list[float]:
    """The box that holds the turned picture on screen (a turned element's box is the box of its turned frame)."""
    return the_object(screen_objects(person))["box"]


@then("no line of words runs into the box that holds the turned picture, in the Flow view")
def _no_words_in_flow(world):
    ann = world.ann
    page_view(ann, False)
    _equal(words_in(ann, held_box_on_screen(ann)), [])


@then("it is the same in the Page view, in the preview and in the PDF")
def _the_same_in_page_view_and_print(world, scene):
    ann = world.ann
    page_view(ann, True)
    _equal(words_in(ann, held_box_on_screen(ann)), [])
    open_print(ann, scene)
    index, item, _ = match(ann, scene, the_object(scene.screen)) or (None, None, None)
    assert item is not None, "the preview does not draw the picture where the screen has it"
    box = box_of(item["corners"])
    _equal(printed_words_in(ann, index, box), [])
    _equal(pdf_words_in(ann, scene, index, box), [])


@then("the box that holds it reaches above the third paragraph, and the words of the second give way to it too")
def _reaches_above(world, scene):
    ann = world.ann
    page_view(ann, False)
    check_reaches_above(ann)


def check_reaches_above(person: Person) -> None:
    box = held_box_on_screen(person)
    _equal(words_in(person, box), [])
    below = person.page.evaluate(
        """([bottom, word]) => [...document.querySelectorAll('[data-testid=text] [data-paragraph]')]
             .filter((p) => p.textContent.includes(word))
             .some((p) => {
               const r = document.createRange()
               r.selectNodeContents(p)
               return [...r.getClientRects()].some((c) => c.top >= bottom)
             })""",
        [box[1] + box[3], NAMES[1]],
    )
    assert below, "no words of the second paragraph went below the turned picture: they did not give way"


@then("it is the same in the Page view and in print")
def _same_in_page_view_and_print(world, scene):
    ann = world.ann
    page_view(ann, True)
    check_reaches_above(ann)
    open_print(ann, scene)
    index, item, _ = match(ann, scene, the_object(scene.screen)) or (None, None, None)
    assert item is not None, "the preview does not draw the picture where the screen has it"
    box = box_of(item["corners"])
    _equal(printed_words_in(ann, index, box), [])
    below = [w for w in printed_words_in(ann, index, (0, box[3], 10_000, 10_000)) if NAMES[1] in w]
    assert below, "in print no words of the second paragraph went below the turned picture"


@then("the words run on under the first and over the second, on screen and in print")
def _over_and_behind_words(world, scene):
    ann = world.ann
    page_view(ann, True)
    screen = screen_objects(ann)
    assert len(screen) == 2, f"expected the two pictures, the screen shows {len(screen)}"
    for o in screen:
        assert words_in(ann, o["box"]), f"no words run through the picture {o['id']} on screen"
    open_print(ann, scene)
    for o in screen:
        found = match(ann, scene, o)
        assert found, f"the preview does not draw the picture {o['id']} where the screen has it"
        assert printed_words_in(ann, found[0], box_of(found[1]["corners"])), (
            f"in print no words run through the picture {o['id']}"
        )


# ========================================================================================= Then: all of a text prints
@then("the preview shows all four, without a note")
def _all_four(world, scene):
    _equal([n for n in scene.notes if n.startswith(OBJECT_NOTES)], [])
    lost = [o for o in scene.screen if match(world.ann, scene, o) is None]
    assert not lost, (
        f"the preview does not draw {[o['id'] for o in lost]} where the screen has it: "
        f"{nearest(world.ann, scene, lost[0])}"
    )
    _equal(len(scene.screen), 4)


@then("each stands on the page where the Page view has it")
def _each_where_page_view_has_it(world, scene):
    for o in scene.screen:
        found = match(world.ann, scene, o)
        assert found and found[2] <= TOLERANCE_PT, (
            f"{o['id']} stands {found[2] if found else '∞'} pt from where Page view has it"
        )


@then("the PDF shows the same")
def _pdf_shows_the_same(world, scene):
    for o in scene.screen:
        index, item, _ = match(world.ann, scene, o)
        same_ink(world.ann, scene, index, box_of(item["corners"], 3))


# ============================================================================================== Then: containers
@then("the preview and the PDF show its drawing where it is on screen")
def _container_drawing(world, scene):
    ann = world.ann
    o = the_object(scene.screen)
    found = match(ann, scene, o)
    assert found and found[2] <= TOLERANCE_PT, (
        f"the preview does not draw the container where the screen has it ({found})"
    )
    assert not [n for n in scene.notes if n.startswith(OBJECT_NOTES)], f"the preview says: {scene.notes}"
    same_ink(ann, scene, found[0], box_of(found[1]["corners"], 3))


@then("the container is not printed")
def _container_not_printed(world, scene):
    assert match(world.ann, scene, the_object(scene.screen)) is None, (
        "something is printed where the empty container is"
    )


@then(parsers.parse('the preview says "{words}"'))
def _the_preview_says(scene, words):
    assert words in scene.notes, f'the preview does not say "{words}": {scene.notes}'


# ============================================================================================== Then: a sheet
@then("the preview and the PDF show the whole picture, none of its corners cut off")
def _whole_picture(world, scene):
    ann = world.ann
    found = match(ann, scene, the_object(scene.screen))
    assert found, "the preview does not draw the picture where the screen has it"
    index, item, _ = found
    wanted = box_of(item["corners"])
    for name, image in (("preview", preview_page(ann, index)), ("PDF", pdf_page(ann, scene, index))):
        drawn = colourful(image, wanted)
        assert drawn, f"the {name} shows no picture"
        apart = max(abs(a - b) for a, b in zip(drawn, wanted, strict=True))
        assert apart <= TOLERANCE_PT + 1, (
            f"the {name} shows the picture from {drawn}, its turned frame reaches "
            f"{tuple(round(v, 1) for v in wanted)}: a corner is cut off"
        )
