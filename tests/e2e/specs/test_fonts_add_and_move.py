"""Add font… and Add to server…: the steps of ``claudiaoffice-log/specs/fonts/fonts-add-and-move.feature`` (E3.13
slice k; D1056–D1059).

Every scenario starts a server of its own (``fonts_world.py``): adding Hausschrift Sans to it would change the
Background of the next one. The font files are made here, with ``claudia_fonts.testing.make_font``. "Studio server"
is the server's own name, which its administrator gives it in Server settings (D1060); history lines name the server
by it.
"""

from __future__ import annotations

import itertools
import os
import re
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import NOT_BUILT, Person, World, eventually, looked_after
from fonts_world import ADMIN, add_style, fonts_server_running, history, joining
from pytest_bdd import given, parsers, scenarios, then, when

from claudia_fonts.testing import make_font

scenarios("../../../claudiaoffice-log/specs/fonts/fonts-add-and-move.feature")

FONTS = '.modal[aria-label="Fonts in this document"]'
HOUSE = "Hausschrift Sans"
CALIBRI = "Calibri"
#: Calibri's notices as Windows has them: what tells the server that it comes with Windows (D1806).
AS_WINDOWS_HAS_IT = {"vendor": "MS  ", "copyright": "© 2014 Microsoft Corporation. All Rights Reserved."}
_documents = itertools.count(1)


@pytest.fixture
def world(browser, request) -> Iterator[World]:
    if NOT_BUILT:
        pytest.skip(NOT_BUILT)
    with fonts_server_running() as running:
        made = World(browser, running.url)
        made.fonts_server = running  # type: ignore[attr-defined]
        yield from looked_after(made, request)


def font_file(tmp_path: Path, name: str, family: str = "Hausschrift Sans", **options) -> str:
    styles = {
        "HausschriftSans-Bold.ttf": "Bold",
        "HausschriftSans-Light.ttf": "Light",
        "HausschriftSans-Black.otf": "Black",
    }
    style = styles.get(name, "Regular")
    return str(make_font(tmp_path / name, family, style, **options))


def families(world: World) -> set[str]:
    return {font["family"] for font in world.fonts_server.call("GET", "/api/fonts")["fonts"]}


def fonts_dialog(person: Person):
    return person.page.locator(FONTS)


def house_line(person: Person, family: str = HOUSE):
    return fonts_dialog(person).locator(f'tr[data-font="{family}"]')


def open_fonts(person: Person) -> None:
    person.menu("Format", "Style", "Fonts…")
    fonts_dialog(person).locator("[data-testid=fonts-list]").wait_for(timeout=10000)


def add_dialog(person: Person, family: str = HOUSE):
    return person.page.locator(f'.modal[aria-label="Add a font for {family}"]')


def choose_files(world: World, person: Person, *paths: str, family: str = HOUSE) -> None:
    """Fonts… ▸ Add font… on ``family``, and the files chosen; their lines are there."""
    open_fonts(person)
    house_line(person, family).locator("[data-testid=add-font]").click()
    dialog = add_dialog(person, family)
    dialog.locator("[data-testid=add-font-files]").set_input_files(list(paths))
    lines = dialog.locator("[data-testid=add-font-lines] li")
    eventually(lambda: _assert(lines.count() == len(paths)), page=person.page)
    world.asked_for_sign_in = dialog.locator("[data-testid=admin-name]").count() > 0  # type: ignore[attr-defined]


def house_status(person: Person, family: str = HOUSE) -> str:
    return house_line(person, family).locator("[data-testid=font-status]").inner_text().strip()


# ---------------------------------------------------------------------------------------------------------- background
@given('"Studio server" has no Hausschrift Sans, and the document "report" asks for it')
def _background(world):
    assert "Hausschrift Sans" not in families(world)
    world.fonts_server.admin("PUT", "/api/admin/settings/name", {"name": "Studio server"})
    ann = Person(world.browser, world.url, f"report-{next(_documents)}-{os.getpid()}", "Ann", "composes")
    world.people["Ann"] = ann
    world.me = world.actor = ann
    ann.create()
    add_style(ann, "footer", "Footer", font="'Hausschrift Sans', sans-serif")


@given(parsers.parse('I am an editor of "{name}"'))
@given("I am an editor and this tab has no administrator's sign-in")
def _editor(world):
    world.actor = joining(world, world.ann, "Ben", "editor")
    assert world.actor.page.evaluate("sessionStorage.getItem('claudia.admin.token')") is None


@given("this tab is signed in to Studio server's settings as an administrator")
def _signed_in(world):
    world.actor = world.ann
    token = world.fonts_server.sign_in()
    world.ann.page.evaluate("token => sessionStorage.setItem('claudia.admin.token', token)", token)


# ------------------------------------------------------------------------------------------------------------ the check
@when("I press Add font… on Hausschrift Sans and choose HausschriftSans.ttf and HausschriftSans-Bold.ttf")
def _check_two(world, tmp_path):
    world.entries = len(history(world.ann))
    regular, bold = (
        font_file(tmp_path, "HausschriftSans.ttf"),
        font_file(tmp_path, "HausschriftSans-Bold.ttf", weight=700),
    )
    choose_files(world, world.actor, regular, bold)


@then("each file has one line with its family, style, size and whether it may be kept")
def _one_line_each(world):
    lines = add_dialog(world.actor).locator("[data-testid=add-font-lines] li")
    said = {
        line.get_attribute("data-file"): (
            line.locator("[data-testid=add-font-description]").inner_text().strip(),
            line.locator("[data-testid=add-font-verdict]").inner_text().strip(),
        )
        for line in lines.all()
    }
    assert said == {
        "HausschriftSans.ttf": ("Hausschrift Sans · Regular · TrueType · 0.1 MB", "✓ may be kept"),
        "HausschriftSans-Bold.ttf": ("Hausschrift Sans · Bold · TrueType · 0.1 MB", "✓ may be kept"),
    }


@then("nothing has changed in the document")
def _nothing_changed(world):
    assert len(history(world.ann)) == world.entries
    assert house_status(world.actor) == "✗ Missing"


# ------------------------------------------------------------------------------------------------- only this document
@when('I add the checked files and choose "Only to this document"')
def _only_here(world, tmp_path):
    person = world.actor
    choose_files(world, person, font_file(tmp_path, "HausschriftSans.ttf"))
    dialog = add_dialog(person)
    assert dialog.locator("[data-testid=add-font-to-document]").is_checked(), "the default without a sign-in"
    dialog.locator("[data-testid=add-font-to-document]").check()
    dialog.locator("[data-testid=add-font-confirm]").click()
    dialog.wait_for(state="detached")


@then(parsers.parse('Hausschrift Sans says "{status}"'))
def _house_says(world, status):
    eventually(lambda: _assert(house_status(world.actor) == status), page=world.actor.page)


@then("I was not asked for a name or a password")
def _not_asked(world):
    assert world.asked_for_sign_in is False


# ---------------------------------------------------------------------------------------------------------- the server
@when(parsers.parse('I choose "Add to {server}"'))
def _choose_server(world, tmp_path, server):
    person = world.actor
    choose_files(world, person, font_file(tmp_path, "HausschriftSans.ttf"))
    add_dialog(person).locator("[data-testid=add-font-to-server]").check()


@then("I am asked for the administrator's name and a password")
def _asked(world):
    dialog = add_dialog(world.actor)
    assert dialog.locator("[data-testid=admin-name]").is_visible()
    assert dialog.locator("[data-testid=admin-password]").is_visible()


@when("I give a wrong password")
def _wrong_password(world):
    dialog = add_dialog(world.actor)
    dialog.locator("[data-testid=admin-name]").fill(ADMIN)
    dialog.locator("[data-testid=admin-password]").fill("not the password")
    dialog.locator("[data-testid=add-font-confirm]").click()


@then("I am told it did not work and nothing is added")
def _told(world):
    person = world.actor
    said = add_dialog(person).locator("[data-testid=admin-error]")
    said.wait_for(timeout=10000)
    assert said.inner_text().startswith("That did not work:") and "Nothing was added." in said.inner_text()
    assert "Hausschrift Sans" not in families(world)
    person.page.keyboard.press("Escape")
    assert house_status(person) == "✗ Missing"
    # the sign-in the page tried was refused, as it should be: the browser logs that answer
    person.errors[:] = [e for e in person.errors if not re.search(r"status of 401", e)]


@when("I add HausschriftSans.ttf to the server from the dialog")
def _add_to_server(world, tmp_path):
    person = world.actor
    choose_files(world, person, font_file(tmp_path, "HausschriftSans.ttf"))
    dialog = add_dialog(person)
    assert dialog.locator("[data-testid=add-font-to-server]").is_checked(), "the default with a sign-in"
    assert dialog.get_by_text(f"Signed in as {ADMIN} ✓").is_visible()
    dialog.locator("[data-testid=add-font-confirm]").click()
    dialog.wait_for(state="detached")


@then(parsers.parse('Hausschrift Sans says "{status}" and "{shown}"'))
def _house_says_shown(world, status, shown):
    _house_says(world, status)
    assert house_line(world.actor).locator("[data-testid=font-shown]").inner_text().startswith(shown)


@then("it is listed under Server settings ▸ Fonts")
def _listed(world):
    token = world.fonts_server.sign_in()
    listed = world.fonts_server.call("GET", "/api/admin/fonts", headers={"authorization": f"Bearer {token}"})
    assert "Hausschrift Sans" in {family["family"] for family in listed["families"]}


@then("the history says that Hausschrift Sans was added to Studio server, naming me and not the administrator account")
def _history(world):
    last = history(world.ann)[-1]
    assert (last["author"], last["summary"]) == ("ann", "Hausschrift Sans was added to Studio server")


# ------------------------------------------------------------------------------------------ a server nobody named
@given("the server has no name of its own")
def _no_name(world):
    world.fonts_server.admin("PUT", "/api/admin/settings/name", {"name": ""})


@then(parsers.parse('the history says "{summary}", and no account\'s name'))
def _history_says(world, summary):
    last = history(world.ann)[-1]
    assert last["summary"] == summary
    assert ADMIN not in last["summary"]


@when("I open Server settings in this tab")
def _open_settings(world):
    world.actor.page.goto(world.url + "/admin/")


@then(parsers.parse('it asks me to name the server, and once I name it "{name}" it no longer asks'))
def _asked_to_name(world, name):
    page = world.actor.page
    notice = page.locator("[data-testid=server-name-notice]")
    notice.wait_for(timeout=10000)
    notice.get_by_role("button", name="Name this server…").click()
    page.locator("[data-testid=server-name]").fill(name)
    page.locator("[data-testid=server-name-save]").click()
    notice.wait_for(state="detached")
    signed_in = {"authorization": f"Bearer {world.fonts_server.sign_in()}"}
    assert world.fonts_server.call("GET", "/api/admin/settings", headers=signed_in)["name"] == name


# ------------------------------------------------------------------------------------------------------------ refusals
@when(parsers.parse('I choose the file "{name}" for Hausschrift Sans'))
def _choose_one(world, tmp_path, name):
    made = {"HausschriftSans-Light.ttf": {"fs_type": 0x0002}, "HausschriftSans-Black.otf": {"weight": 900, "cff": True}}
    options = made.get(name, {})
    family = "Arial" if name == "Arial.ttf" else "Hausschrift Sans"
    choose_files(world, world.actor, font_file(tmp_path, name, family, **options))


@then(parsers.parse('the check says "{said}" and the add button says there is nothing to add'))
def _check_says(world, said):
    dialog = add_dialog(world.actor)
    assert dialog.locator("[data-testid=add-font-verdict]").inner_text().strip() == f"✗ {said}"
    assert dialog.locator("[data-testid=add-font-nothing]").inner_text() == "Nothing to add: no file passed the check."
    assert dialog.locator("[data-testid=add-font-confirm]").is_disabled()


# -------------------------------------------------------------------------------------------------------- CFF outlines
@then(parsers.parse('the check says "may be kept" and "{note}"'))
def _check_may_keep(world, note):
    dialog = add_dialog(world.actor)
    assert dialog.locator("[data-testid=add-font-verdict]").inner_text().strip() == "✓ may be kept"
    said = dialog.locator("[data-testid=add-font-note]")
    assert said.inner_text().strip() == note
    # a note, drawn like the dialog's other notes, not in the colour of a refusal (UX-107)
    colour = "e => getComputedStyle(e).color"
    assert said.evaluate(colour) == dialog.locator("[data-testid=add-font-description]").evaluate(colour)
    assert not dialog.locator("[data-testid=add-font-why]").count()


@when("I add it only to this document")
def _add_chosen_here(world):
    dialog = add_dialog(world.actor)
    dialog.locator("[data-testid=add-font-to-document]").check()
    dialog.locator("[data-testid=add-font-confirm]").click()
    dialog.wait_for(state="detached")


@then(parsers.parse('its line says "{note}"'))
def _line_says(world, note):
    said = house_line(world.actor).locator("[data-testid=font-print-note]")
    eventually(lambda: _assert(said.inner_text() == note), page=world.actor.page)


# ------------------------------------------------------------------------------------------------------ another editor
@given(parsers.parse('Ben is an editor of "{name}" with the dialog open'))
def _ben_looks(world, name):
    world.ben = joining(world, world.ann, "Ben", "editor")
    open_fonts(world.ben)
    assert house_status(world.ben) == "✗ Missing"


@when("I add Hausschrift Sans to this document")
def _ann_adds(world, tmp_path):
    world.actor = world.ann
    _only_here(world, tmp_path)


@then(parsers.parse('Ben\'s line of Hausschrift Sans changes to "{status}" without his reloading'))
def _ben_sees(world, status):
    eventually(lambda: _assert(house_status(world.ben) == status), page=world.ben.page)


# ------------------------------------------------------------------- a font that comes with Windows (D1806, CODE-148)
@given('the document "report" asks for Calibri, which Studio server does not have')
def _asks_for_calibri(world):
    assert CALIBRI not in families(world)
    add_style(world.ann, "table-text", "Table text", font="Calibri, sans-serif")


@when("I press Add font… on Calibri and choose calibri.ttf as Windows has it")
def _choose_calibri(world, tmp_path):
    calibri = make_font(tmp_path / "calibri.ttf", CALIBRI, "Regular", **AS_WINDOWS_HAS_IT)
    choose_files(world, world.actor, str(calibri), family=CALIBRI)


@then('the check says "✓ may be kept"')
def _calibri_may_be_kept(world):
    verdict = add_dialog(world.actor, CALIBRI).locator("[data-testid=add-font-verdict]")
    assert verdict.inner_text().strip() == "✓ may be kept"


@then(parsers.parse('"Add to Studio server" cannot be chosen, and says "{words}"'))
def _not_to_the_server(world, words):
    dialog = add_dialog(world.actor, CALIBRI)
    server = dialog.locator("[data-testid=add-font-to-server]")
    eventually(lambda: _assert(server.is_disabled()), page=world.actor.page)
    assert not server.is_checked(), "the signed-in default moved to the document"
    assert dialog.locator("[data-testid=add-font-to-document]").is_checked()
    said = dialog.locator("[data-testid=add-font-not-on-server]")
    assert said.inner_text().strip() == words
    assert server.get_attribute("aria-describedby") == said.get_attribute("id"), "a screen reader hears why"


@when('I add it "Only to this document"')
def _calibri_here(world):
    dialog = add_dialog(world.actor, CALIBRI)
    dialog.locator("[data-testid=add-font-confirm]").click()
    dialog.wait_for(state="detached")


@then(parsers.parse('Calibri says "{status}"'))
def _calibri_says(world, status):
    eventually(lambda: _assert(house_status(world.actor, CALIBRI) == status), page=world.actor.page)
    assert not house_line(world.actor, CALIBRI).locator("[data-testid=add-to-server]").count()
    token = world.fonts_server.sign_in()
    listed = world.fonts_server.call("GET", "/api/admin/fonts", headers={"authorization": f"Bearer {token}"})
    assert CALIBRI not in {family["family"] for family in listed["families"]}, "the server took nothing"


def _assert(condition) -> None:
    assert condition
