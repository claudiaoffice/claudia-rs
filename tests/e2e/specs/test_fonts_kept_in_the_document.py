"""What a document keeps of its fonts: the steps of ``claudiaoffice-log/specs/fonts/fonts-kept-in-the-document.feature``
(E3.13 slices g, i and j; D1044, D1048, D1053).

Steps are written for what a browser shows: the box "Also keep the fonts this server has" and Add font… (slice k) in
Fonts…. The scenarios whose words are about the document file, a download or an export carry the tag of the server
test that checks them; the others without step code skip with their words.
"""

from __future__ import annotations

import re

from fonts_world import connected
from pytest_bdd import given, parsers, scenarios, then, when

from claudia_fonts.testing import make_font

scenarios("../../../claudiaoffice-log/specs/fonts/fonts-kept-in-the-document.feature")

DIALOG = '.modal[aria-label="Fonts in this document"]'
BOX = "[data-testid=keep-server-fonts]"


@given('"Studio server" ships Inter and Fraunces, and has no Source Serif 4')
def _studio_server(world):
    ann = world.join("Ann")
    ann.page.goto(world.url + "/", wait_until="domcontentloaded")
    families = ann.page.evaluate("fetch('/api/fonts').then(r => r.json()).then(l => l.fonts.map(f => f.family))")
    assert {"Inter", "Fraunces"} <= set(families)
    assert "Source Serif 4" not in families


@when("I open Fonts… in a document that uses Inter")
def _open_fonts(world):
    ann = world.ann
    ann.create()
    ann.menu("Format", "Style", "Fonts…")
    ann.page.locator(f"{DIALOG} [data-testid=fonts-list]").wait_for(timeout=10000)


@then('the box "Also keep the fonts this server has" is not ticked')
def _not_ticked(world):
    assert not world.ann.page.locator(f"{DIALOG} {BOX}").is_checked()


@when("I tick it")
def _tick(world):
    box = world.ann.page.locator(f"{DIALOG} {BOX}")
    world.cost = box.locator("xpath=..").inner_text()  # what the box said before it was ticked
    box.check()


@then("it says what it costs in megabytes")
def _cost(world):
    assert re.search(r"\(\+\d+\.\d MB\)", world.cost), world.cost


@then("the document also keeps Inter and Fraunces")
def _keeps(world):
    page = world.ann.page
    for family in ("Inter", "Fraunces"):
        status = page.locator(f'{DIALOG} tr[data-font="{family}"] [data-testid=font-status]')
        status.filter(has_text="Kept").wait_for(timeout=10000)
        assert status.inner_text().strip() == "✓ Kept"


# ---------------------------------------------------------------------------------------------- Add font… (slice k)
SERIF = "Source Serif 4"


def serif_line(page):
    return page.locator(f'{DIALOG} tr[data-font="{SERIF}"]')


@given('a document whose style "Quote" asks for Source Serif 4, and I hold the font file')
def _quote(world, tmp_path):
    world.ann.create()
    connected(world.ann, ("change_style", {"style": "quote", "set": {"font-family": f"'{SERIF}', serif"}}))
    world.font_file = str(make_font(tmp_path / "SourceSerif4-Regular.ttf", SERIF))


@when("I add Source Serif 4 to this document")
def _add_serif(world):
    page = world.ann.page
    world.ann.menu("Format", "Style", "Fonts…")
    serif_line(page).locator("[data-testid=add-font]").click()
    adding = page.locator(f'.modal[aria-label="Add a font for {SERIF}"]')
    adding.locator("[data-testid=add-font-files]").set_input_files(world.font_file)
    adding.locator("[data-testid=add-font-lines] li").wait_for(timeout=10000)
    adding.locator("[data-testid=add-font-confirm]").click()
    adding.wait_for(state="detached")


@then(parsers.parse('the line of Source Serif 4 says "{status}"'))
def _serif_says(world, status):
    said = serif_line(world.ann.page).locator("[data-testid=font-status]")
    said.filter(has_text=status[2:]).wait_for(timeout=10000)
    assert said.inner_text().strip() == status


@then("the document opens as written on a server that has no Source Serif 4")
def _opens_as_written(world):
    world.ann.reopen()
    world.ann.menu("Format", "Style", "Fonts…")
    _serif_says(world, "✓ Kept")
    sentence = world.ann.page.locator(f"{DIALOG} [data-testid=fonts-sentence]").inner_text().strip()
    assert re.fullmatch(r"All \d+ fonts are as written\.", sentence), sentence
