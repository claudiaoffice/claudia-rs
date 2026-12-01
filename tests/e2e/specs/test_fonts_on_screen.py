"""The editors draw with the document's font files: the steps of
``claudiaoffice-log/specs/fonts/fonts-on-screen.feature`` (E3.13 slice h, D1045).

What a person cannot see but the scenarios are about is which file draws the letters. The page says it in two places a
step can read without asking the app: the fonts registered in the page (``document.fonts``, family and state) and the
names the print preview gives each file (``claudia-print-<first 16 of its SHA-256>``); the files themselves are the
``font_file`` answers the page heard on its connection.
"""

from __future__ import annotations

from conftest import eventually
from pytest_bdd import given, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/fonts/fonts-on-screen.feature")

TITLE = "Fraunces on the screen"
TEXT = "[data-testid=text]"
FIRST = f"{TEXT} [data-paragraph] >> nth=0"

# Every answer that carries a font file reaches the page half a second late; the page notes when each arrived, and
# what the text looked like when it was first drawn (its width, and whether a Fraunces file was there to draw it).
SLOW_FONTS = """
(() => {
  window.__arrived = []
  const Native = window.WebSocket
  window.WebSocket = class extends Native {
    set onmessage(handle) {
      super.onmessage = (event) => {
        const font = typeof event.data === 'string' && event.data.includes('"axes"') && event.data.includes('"data"')
        if (!font) return handle.call(this, event)
        setTimeout(() => { window.__arrived.push(performance.now()); handle.call(this, event) }, 500)
      }
    }
    get onmessage() { return super.onmessage }
  }
  new MutationObserver((_, watching) => {
    const first = document.querySelector('[data-testid=text] [data-paragraph]')
    if (!first || !first.textContent.trim()) return
    watching.disconnect()
    const words = document.createRange()
    words.selectNodeContents(first)
    window.__firstDraw = {
      at: performance.now(),
      width: words.getBoundingClientRect().width,
      fraunces: [...document.fonts].some((f) => f.family === 'Fraunces' && f.status === 'loaded'),
    }
  }).observe(document, { childList: true, subtree: true, characterData: true })
})()
"""


def title_width(page) -> float:
    return page.evaluate(
        """() => { const r = document.createRange()
                   r.selectNodeContents(document.querySelector('[data-testid=text] [data-paragraph]'))
                   return r.getBoundingClientRect().width }"""
    )


def fraunces_files(person) -> set[str]:
    """The Fraunces files the page was sent through its document's connection."""
    return {a["sha256"] for a in person.answers if a.get("family") == "Fraunces" and "data" in a}


@given("a document set in Fraunces that the server has")
def _set_in_fraunces(world):
    ann = world.join("Ann")
    ann.create()
    page = ann.page
    page.click(TEXT)
    page.keyboard.type(TITLE)
    page.click(FIRST)
    page.click("[data-testid=style-button]")
    page.click("[data-style=title]")  # the title style is set in Fraunces
    eventually(lambda: _assert("Fraunces" in page.eval_on_selector(FIRST, "e => getComputedStyle(e).fontFamily")))
    eventually(lambda: _assert(fraunces_files(ann)), page=page)


@given("the document's fonts take half a second to arrive")
def _slow_fonts(world):
    _set_in_fraunces(world)
    world.ann.context.add_init_script(SLOW_FONTS)


@when("I look at the text and at the print preview")
def _look(world):
    ann = world.ann
    ann.menu("File", "Print")
    ann.page.wait_for_selector("[data-testid=print-pages] .page svg text", timeout=30000)


@when("I open it")
def _open(world):
    world.ann.answers.clear()
    world.ann.reopen()


@then("both are drawn with the same Fraunces file")
def _same_file(world):
    page = world.ann.page
    sent = fraunces_files(world.ann)
    assert sent, "the page was sent the Fraunces files of the document"
    # The page's own heading font is Fraunces too (tokens.css); Firefox leaves the weights it does not use unloaded, so
    # only the faces made from the document's files count: one loaded face for each file it was sent.
    drawn = page.evaluate("[...document.fonts].filter(f => f.family === 'Fraunces').map(f => f.status)")
    assert drawn.count("loaded") >= len(sent), f"the text is drawn with Fraunces files of the page: {drawn}"
    assert page.evaluate("document.fonts.check('16px Fraunces')"), "the page can draw Fraunces without waiting"
    printed = page.eval_on_selector_all(
        "[data-testid=print-pages] .page svg text",
        f"""els => els.filter(e => e.textContent.trim() && {TITLE!r}.includes(e.textContent.trim()))
                    .map(e => /claudia-print-([0-9a-f]{{16}})/.exec(e.getAttribute('style'))[1])""",
    )
    assert printed, "the title is in the print preview"
    assert set(printed) <= {sha[:16] for sha in sent}, "the preview draws the title with a file the editor has"


@then("the text is drawn when they have arrived, and does not change after")
def _drawn_once(world):
    page = world.ann.page
    eventually(lambda: _assert(page.evaluate("window.__firstDraw")), page=page)
    first = page.evaluate("window.__firstDraw")
    arrived = page.evaluate("window.__arrived")
    assert arrived, "the font files came late"
    assert first["fraunces"], "the title was first drawn with the Fraunces file"
    assert first["at"] >= max(arrived), "the text waited for its fonts"
    page.wait_for_timeout(1500)
    assert abs(title_width(page) - first["width"]) < 0.5, "the text was not drawn again in other letters"


def _assert(condition) -> None:
    assert condition
