"""The steps of ``claudiaoffice-log/specs/fonts/fonts-get.feature`` for Get and Get all in Fonts… (E3.13 slice d, d2;
D1800, D1802, D1803). The Background and the Server settings ▸ Fonts steps are in ``fonts_get_settings_steps.py``;
``test_fonts_get.py`` binds the whole file.

Studio server's font sources are the test's (``tests/e2e/font_sources/sitecustomize.py``): Google Fonts has Lato and
Lora, the Liberation fonts have Liberation Serif, and their files lie in the server's folder. ``orders`` tells the fake
font sources to be slow (a page sees a Get while it runs) or unreachable. Nothing reaches the internet.
"""

from __future__ import annotations

import itertools
import os
import re

from conftest import Person, World, eventually
from fonts_get_settings_steps import (
    FONTS_DIALOG,
    fonts_row,
    open_fonts_dialog,
    served_families,
    studio,
)
from fonts_world import add_style, connected, history, joining
from playwright.sync_api import expect
from pytest_bdd import given, parsers, then, when

from claudia_core import CreateStyle, StyleDef, encode

#: How long a Get may take here: a slow font source answers each of a family's three files a second late.
GOT_WITHIN = 30_000
_documents = itertools.count(1)


def orders(world: World, words: str) -> None:
    """What the test's font sources do with the next downloads (``font_sources/sitecustomize.py``)."""
    (studio(world).folder / "font-sources" / "orders").write_text(words, encoding="utf-8")


def owner(world: World) -> Person:
    """Ann, who made "report" (the Background)."""
    return world.people["Ann"]


def me(world: World) -> Person:
    assert world.me is not None
    return world.me


def dialog_of(person: Person):
    """Fonts…, opened if it is not open yet."""
    dialog = person.page.locator(FONTS_DIALOG)
    return dialog if dialog.count() else open_fonts_dialog(person)


def row_of(person: Person, family: str):
    return dialog_of(person).locator(f'tr[data-font="{family}"]')


def get_button(person: Person, family: str, source: str = "Google Fonts"):
    return row_of(person, family).get_by_role("button", name=f"Get {family} from {source}")


def press_get(person: Person, family: str) -> None:
    get_button(person, family).click()


def says(person: Person, family: str, status: str) -> None:
    expect(row_of(person, family).locator("[data-testid=font-status]")).to_have_text(status, timeout=GOT_WITHIN)


def drawn_in(person: Person, family: str) -> None:
    """The page was sent the family's files through its document's connection and draws with them."""
    page = person.page

    def check() -> None:
        assert any(a.get("family") == family and "data" in a for a in person.answers), f"no {family} file came"
        assert page.evaluate(f"[...document.fonts].some(f => f.family === {family!r} && f.status === 'loaded')")

    eventually(check, GOT_WITHIN / 1000, page=page)


def history_lines(person: Person, summary: str) -> list[dict]:
    return [step for step in history(person) if step["summary"] == summary and step["origin"] == "do"]


# ------------------------------------------------------------------------------------------------------------- givens
@given('I am an editor of "report"')
def _an_editor(world):
    world.me = joining(world, owner(world), "Ben", "editor")


@given('I am a viewer of "report"')
def _a_viewer(world):
    world.me = joining(world, owner(world), "Vera", "viewer")


@given('a presentation "talk" asks for Lato, which Studio server does not have')
def _talk(world):
    talk = Person(world.browser, world.url, f"talk-{next(_documents)}-{os.getpid()}", "Ann", "creates")
    world.people["Talk"] = talk
    world.me = talk
    talk.create()
    style = StyleDef("asks-for-lato", "Asks for Lato", "", "body-text", {"font-family": "'Lato', sans-serif"})
    connected(talk, ("apply", {"command": encode(CreateStyle(style))}))
    assert fonts_row(talk, "Lato")["status"] == "missing"


@given('Ann and Ben both have "report" open with Fonts… open')
def _both_open(world):
    world.me = owner(world)
    ben = joining(world, owner(world), "Ben", "editor")
    dialog_of(owner(world))
    dialog_of(ben)


@given('an editor of "letter" is getting Lora')
def _letter_getting(world):
    letter = Person(world.browser, world.url, f"letter-{next(_documents)}-{os.getpid()}", "Lea", "composes")
    world.people["Lea"] = letter
    letter.create()
    add_style(letter, "asks-for-lora", "Asks for Lora", font="'Lora', serif")
    orders(world, "slow 3")
    press_get(letter, "Lora")
    expect(row_of(letter, "Lora").locator("[data-testid=font-getting]")).to_contain_text("Getting…")


@given('I got Lato for "report"')
def _got_lato(world):
    world.me = owner(world)
    [answer] = connected(owner(world), ("get_fonts", {"families": ["Lato"]}))
    assert answer["got"] == ["Lato"]


@given("Google Fonts cannot be reached from Studio server")
def _unreachable(world):
    orders(world, "unreachable")


# -------------------------------------------------------------------------------------------------------------- whens
@when("I open Fonts… and press Get on Lato")
def _open_and_get(world):
    orders(world, "slow 1")
    press_get(me(world), "Lato")


@when("I open Fonts…")
def _open(world):
    dialog_of(me(world))


@when(parsers.parse('I open Fonts… and press "{label}"'))
def _open_and_get_all(world, label):
    dialog_of(me(world)).get_by_role("button", name=label).click()


@when("I press Get on Lato and close Fonts… at once")
def _get_and_close(world):
    orders(world, "slow 1")
    press_get(me(world), "Lato")
    dialog = dialog_of(me(world))
    dialog.locator('.buttons .btn:text-is("Close")').click()
    expect(dialog).to_have_count(0)


@when("Ann presses Get on Lato")
def _ann_gets(world):
    orders(world, "slow 1")
    press_get(owner(world), "Lato")


@when('I press Get on Lora in "report"')
def _get_lora(world):
    world.me = owner(world)
    press_get(owner(world), "Lora")


@when("I press Get on Lato")
def _press_get(world):
    press_get(me(world), "Lato")


@when("I undo")
def _undo(world):
    me(world).menu("Edit", "Undo")


# -------------------------------------------------------------------------------------------------------------- thens
@then('the Lato row says "Getting…" with how much of it has arrived')
def _getting(world):
    row = row_of(me(world), "Lato")
    progress = re.compile(r"^\s*Getting… \d+(\.\d)? of \d+\.\d MB\s*$")
    expect(row.locator("[data-testid=font-getting]")).to_have_text(progress)
    expect(get_button(me(world), "Lato")).to_be_disabled()
    expect(row.get_by_role("button", name="Add font…")).to_be_disabled()


@then('then Lato says "✓ As written" with "got from Google Fonts just now"')
def _as_written_just_now(world):
    says(me(world), "Lato", "✓ As written")
    getting = row_of(me(world), "Lato").locator("[data-testid=font-getting]")
    expect(getting).to_have_text("got from Google Fonts just now")


@then(parsers.parse('the history has one line "<me> got {rest}"'))
def _one_line(world, rest):
    lines = history_lines(me(world), f"got {rest}")
    assert [line["author"] for line in lines] == [me(world).name.lower()], lines


@then(parsers.parse('the history has the line "<me> got {rest}"'))
def _the_line(world, rest):
    eventually(lambda: _assert(history_lines(me(world), f"got {rest}")), GOT_WITHIN / 1000)
    assert history_lines(me(world), f"got {rest}")[-1]["author"] == me(world).name.lower()


@then("the text in Lato is drawn in Lato")
def _drawn_in_lato(world):
    drawn_in(me(world), "Lato")


@then("a moment later the text in Lato is drawn in Lato")
def _drawn_in_lato_later(world):
    drawn_in(me(world), "Lato")


@then("Lato, Lora and Liberation Serif have Get, and Calibri has none")
def _which_have_get(world):
    expect(get_button(me(world), "Lato")).to_be_visible()
    expect(get_button(me(world), "Lora")).to_be_visible()
    expect(get_button(me(world), "Liberation Serif", "the Liberation fonts")).to_be_visible()
    expect(row_of(me(world), "Calibri").get_by_role("button", name=re.compile(r"^Get\b"))).to_have_count(0)
    expect(row_of(me(world), "Calibri").get_by_role("button", name="Add font…")).to_be_visible()


@then("Calibri's line says it is Microsoft's font, which no font source has")
def _calibri_microsofts(world):
    expect(dialog_of(me(world)).locator("[data-testid=windows-note]")).to_have_text(
        "Calibri is Microsoft's font: no font source has it, so no Get. Add font… keeps it in this document where its "
        "maker allows it."
    )


@then(parsers.parse('the sentence at the top offers "{label}"'))
def _offers(world, label):
    dialog = dialog_of(me(world))
    expect(dialog.locator("[data-testid=get-all]")).to_have_text(label)
    expect(dialog.locator("[data-testid=get-all-line]")).to_have_text(
        re.compile(r"^Lato and Lora from Google Fonts · Liberation Serif from the Liberation fonts · about \d+\.\d MB$")
    )


@then('Lato and Lora say "✓ As written", and Liberation Serif says "✓ As written"')
def _all_as_written(world):
    for family in ("Lato", "Lora", "Liberation Serif"):
        says(me(world), family, "✓ As written")


@then("the history has one line naming the three fonts and where each came from")
def _get_all_line(world):
    summary = (
        "got 3 fonts for Studio server: Lato and Lora from Google Fonts, Liberation Serif from the Liberation fonts"
    )
    lines = history_lines(me(world), summary)
    assert [line["author"] for line in lines] == [me(world).name.lower()], history(me(world))[-3:]
    # nothing may break differently any more, so the notice on opening, which said Lato and Lora were missing, goes
    expect(me(world).page.locator("[data-testid=font-notice]")).to_have_count(0)


@then('Lato says "✓ As written"')
def _lato_as_written(world):
    says(me(world), "Lato", "✓ As written")


@then('no row has a Get button and there is no "Get all"')
def _no_get_for_a_viewer(world):
    dialog = dialog_of(me(world))
    says(me(world), "Lato", "✗ Missing")  # she sees what is missing
    expect(dialog.get_by_role("button", name=re.compile(r"^Get\b"))).to_have_count(0)
    expect(dialog.locator("[data-testid=get-all]")).to_have_count(0)


@then('Ben\'s Lato row says "Getting…" too')
def _ben_getting(world):
    expect(row_of(world.people["Ben"], "Lato").locator("[data-testid=font-getting]")).to_contain_text("Getting…")


@then('then Ben\'s Lato row says "✓ As written"')
def _ben_as_written(world):
    says(world.people["Ben"], "Lato", "✓ As written")


@then('the Lora row says "Waiting: Lora is being got for another document on this server"')
def _waiting(world):
    expect(row_of(me(world), "Lora").locator("[data-testid=font-getting]")).to_have_text(
        "Waiting: Lora is being got for another document on this server"
    )


@then('then Lora says "✓ As written"')
def _lora_as_written(world):
    says(me(world), "Lora", "✓ As written")
    says(world.people["Lea"], "Lora", "✓ As written")


@then('the step is undone, and Lato still says "✓ As written", since Studio server has it now')
def _undone(world):
    eventually(lambda: _assert(history(me(world))[-1]["origin"] == "undo"), page=me(world).page)
    assert fonts_row(me(world), "Lato")["written_with"] is None
    says(me(world), "Lato", "✓ As written")


@then("Studio server still has Lato")
def _still_has_lato(world):
    assert "Lato" in served_families(world)


@then('the Lato row says "Google Fonts could not be reached from this server. Nothing changed. Try again later."')
def _not_reached(world):
    expect(row_of(me(world), "Lato").locator("[data-testid=font-getting]")).to_have_text(
        "Google Fonts could not be reached from this server. Nothing changed. Try again later.", timeout=GOT_WITHIN
    )


@then("Lato still offers Get")
def _still_offers_get(world):
    expect(get_button(me(world), "Lato")).to_be_enabled()
    says(me(world), "Lato", "✗ Missing")


def _assert(condition: object) -> None:
    assert condition
