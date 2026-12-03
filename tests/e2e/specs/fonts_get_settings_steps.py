"""The steps of ``claudiaoffice-log/specs/fonts/fonts-get.feature`` for Server settings ▸ Fonts (E3.13 slice d, d3;
D1803, D1804, D1805): the switch, the space got fonts take and its limit, a got collection's card, and removing a
collection for real. ``test_fonts_get_settings.py`` binds them one scenario at a time.

"Studio server" is a server of every app with only the fonts that ship with Claudia, so that Lato, Lora, Liberation
Serif and Calibri are not on it (Calibri and Liberation Serif are drawn in Carlito and Tinos). Its font sources are
the test's (``studio_server_running``); nothing reaches the internet. For the settings page a font "got from Google
Fonts" is made here and added the way a Get adds it, with ``add_collection(..., got=True)`` in the server's folder of
added collections, which the server reads again after a scratch collection is added and removed through its settings.
The Get itself is ``fonts_get_steps.py``'s.
"""

from __future__ import annotations

import contextlib
import itertools
import json
import os
import re
import tempfile
import urllib.request
from collections.abc import Iterator
from pathlib import Path

from conftest import BUILT, Person, World, eventually
from fonts_world import ADMIN, ADMIN_PASSWORD, FontsServer, add_style, connected, put_administrators
from live import server
from playwright.sync_api import expect
from pytest_bdd import given, parsers, then, when

from claudia_fonts import Catalogue, add_collection
from claudia_fonts.testing import make_font, write_font_sources

FONTS_DIALOG = '.modal[aria-label="Fonts in this document"]'
SWITCH = "Get open fonts when a document asks for them"
ASKED_FOR = ("Lato", "Lora", "Liberation Serif", "Calibri")
GOT_ON = "2026-12-01"
#: How long a change of the settings page may take: the page first loads every family's preview font, whose WOFF2
#: copy the server makes in seconds each (PERF-09), and the browser sends the change after those requests.
CHANGED_WITHIN = 30_000
_documents = itertools.count(1)


#: What makes a server's font sources the test's (``tests/e2e/font_sources/sitecustomize.py``).
FONT_SOURCES = Path(__file__).resolve().parent.parent / "font_sources"


@contextlib.contextmanager
def studio_server_running() -> Iterator[FontsServer]:
    """Studio server, with an administrator and only the fonts shipped with Claudia, while the ``with`` lasts. Its font
    sources are the test's: Google Fonts has Lato and Lora, the Liberation fonts Liberation Serif, and their files lie
    in ``<folder>/font-sources``, from where the server's downloads are answered."""
    with tempfile.TemporaryDirectory(prefix="claudia-fonts-get-") as folder:
        root = Path(folder)
        put_administrators(root / "state")
        sources = root / "font-sources"
        (sources / "sources.lock.json").parent.mkdir()
        (sources / "sources.lock.json").write_text(json.dumps(write_font_sources(sources)), encoding="utf-8")
        path = os.pathsep.join(p for p in (str(FONT_SOURCES), os.environ.get("PYTHONPATH", "")) if p)
        env = {"PYTHONPATH": path, "CLAUDIA_E2E_FONT_SOURCES": str(sources)}
        with server(root, "--web", str(BUILT), env=env) as running:
            yield FontsServer(root, running.url)


class SettingsPage:
    """Server settings in a browser window of its own, signed in as the administrator."""

    def __init__(self, browser, url: str):
        self.context = browser.new_context(viewport={"width": 1200, "height": 1000})
        self.page = self.context.new_page()
        self.errors: list[str] = []
        self.page.on("pageerror", lambda e: self.errors.append(f"pageerror: {e}"))
        self.page.on("console", lambda m: m.type == "error" and self.errors.append(m.text))
        self.url = url
        self.signed_in = False

    def sign_in(self) -> None:
        self.page.goto(self.url + "/admin/")
        self.page.fill("input[autocomplete=username]", ADMIN)
        self.page.fill("input[type=password]", ADMIN_PASSWORD)
        self.page.click("button:text-is('Sign in')")
        self.page.wait_for_selector("nav")
        self.signed_in = True

    def fonts(self):
        """Server settings ▸ Fonts, opened (and signed in first) if it is not open yet."""
        if not self.signed_in:
            self.sign_in()
        if self.page.locator("[data-testid=got-space]").count() == 0:
            self.page.get_by_role("navigation").get_by_text("Fonts", exact=True).click()
            self.page.wait_for_selector("[data-testid=got-space]")
        return self.page

    def card(self, name: str):
        return self.fonts().locator("li.card", has=self.page.locator("h3", has_text=name))

    def close(self) -> None:
        self.context.close()


def settings_page(world: World) -> SettingsPage:
    return world.settings_page  # type: ignore[attr-defined]


def studio(world: World) -> FontsServer:
    return world.fonts_server  # type: ignore[attr-defined]


def served_families(world: World) -> set[str]:
    return {font["family"] for font in studio(world).call("GET", "/api/fonts")["fonts"]}


def got(world: World, family: str) -> None:
    """``family`` got from Google Fonts for Studio server, as a Get adds it (D1804), and read by the server."""
    made = studio(world).folder / "made"
    made.mkdir(exist_ok=True)
    font = make_font(made / f"{family}-Regular.ttf", family)
    add_collection(
        studio(world).folder / "state" / "fonts",
        [(font.name, font.read_bytes())],
        Catalogue.from_collections([]),
        name=f"{family} · Google Fonts",
        licence="OFL-1.1",
        redistributable=True,
        added_by="",
        added=GOT_ON,
        source=f"https://github.com/google/fonts/tree/3be84ec/ofl/{family.lower()}",
        version="google/fonts@3be84ec",
        got=True,
    )
    _read_fonts_again(world)
    assert family in served_families(world)


def _read_fonts_again(world: World) -> None:
    """Make the running server read its fonts again: a scratch collection added and removed through its settings."""
    server_ = studio(world)
    font = make_font(server_.folder / "made" / "Scratch-Regular.ttf", "Scratch Sans")
    held = server_.admin("POST", "/api/admin/fonts/files", font.read_bytes(), **{"x-claudia-name": font.name})
    page = server_.admin(
        "POST",
        "/api/admin/fonts/collections",
        {"name": "scratch", "licence": "OFL-1.1", "may_go": "anywhere", "files": [held["token"]]},
    )
    [scratch] = [c["id"] for c in page["collections"] if c["name"] == "scratch"]
    server_.admin("DELETE", f"/api/admin/fonts/collections/{scratch}", {})


def fonts_row(person: Person, family: str) -> dict:
    """The row of ``family`` in Fonts…, as the document's own connection answers it."""
    [answer] = connected(person, ("fonts_in_document", {}))
    return next(row for row in answer["fonts"] if row["family"] == family)


def open_fonts_dialog(person: Person):
    person.menu("Format", "Style", "Fonts…")
    dialog = person.page.locator(FONTS_DIALOG)
    dialog.locator("[data-testid=fonts-list]").wait_for(timeout=10000)
    return dialog


# ---------------------------------------------------------------------------------------------------------- background
@given('"Studio server" gets open fonts when a document asks for them')
def _gets_open_fonts(world):
    studio(world).admin("PUT", "/api/admin/settings/name", {"name": "Studio server"})
    assert studio(world).admin("GET", "/api/admin/fonts", b"")["getting"]["on"] is True


@given('the document "report" asks for Lato, Lora, Liberation Serif and Calibri, which Studio server does not have')
def _report_asks(world):
    ann = Person(world.browser, world.url, f"report-{next(_documents)}-{os.getpid()}", "Ann", "composes")
    world.people["Ann"] = ann
    world.me = ann
    ann.create()
    for n, family in enumerate(ASKED_FOR, start=1):
        add_style(ann, f"asks-{n}", f"Asks for {family}", font=f"'{family}', serif")
    assert not served_families(world) & set(ASKED_FOR)


# ------------------------------------------------------------------------------------------------------------- givens
@given("I am signed in to Studio server's settings")
def _signed_in(world):
    settings_page(world).sign_in()


@given("Studio server got Lato and Lora from font sources")
def _got_lato_and_lora(world):
    got(world, "Lato")
    got(world, "Lora")


@given('Studio server got Lato, and "report" pins it and is open')
def _got_lato_pinned(world):
    got(world, "Lato")
    add_style(world.ann, "pull-quote", "Pull quote", font="Lato")  # a step after the Get pins Lato (D1043)
    assert fonts_row(world.ann, "Lato")["status"] == "as-written"
    lato = [f["sha256"] for f in studio(world).call("GET", "/api/fonts")["fonts"] if f["family"] == "Lato"]
    for sha256 in lato:  # a browser asked for it, so the server made its copy for browsers
        with urllib.request.urlopen(f"{world.url}/api/fonts/{sha256}.woff2", timeout=60) as answer:
            assert answer.status == 200
    world.lato_copies = [studio(world).folder / "state" / "webfonts" / f"{s}.woff2" for s in lato]  # type: ignore[attr-defined]
    assert world.lato_copies and all(path.is_file() for path in world.lato_copies)  # type: ignore[attr-defined]


# -------------------------------------------------------------------------------------------------------------- whens
@when(f'I switch off "{SWITCH}"')
def _switch_off(world):
    """An editor of "report" has Fonts… open already, with its Get buttons (edge case 21: they go at once)."""
    gets = open_fonts_dialog(world.ann).get_by_role("button", name=re.compile(r"^Get\b"))
    expect(gets).to_have_count(4)
    page = settings_page(world).fonts()
    switch = page.get_by_role("switch", name=SWITCH)
    expect(switch).to_be_checked()
    switch.press("Space")  # keyboard alone
    expect(page.get_by_text("Getting open fonts is off.")).to_be_visible(timeout=CHANGED_WITHIN)


@when("I open Server settings ▸ Fonts")
def _open_fonts_page(world):
    settings_page(world).fonts()


@when(parsers.parse("I change the limit for fonts got from font sources to {megabytes:d} MB"))
def _change_limit(world, megabytes):
    page = settings_page(world).fonts()
    page.locator("[data-testid=change-limit]").click()
    dialog = page.locator('.modal[aria-label="Change limit"]')
    dialog.locator("input").fill(str(megabytes))
    dialog.locator("input").press("Enter")
    dialog.wait_for(state="detached")
    expect(page.get_by_text("Limit changed.")).to_be_visible(timeout=CHANGED_WITHIN)


@when('I choose Remove collection… on "Lato · Google Fonts"')
def _choose_remove(world):
    card = settings_page(world).card("Lato · Google Fonts")
    card.get_by_role("button", name="More for Lato · Google Fonts").click()
    card.get_by_role("menuitem", name="Remove collection…").click()
    settings_page(world).page.locator('.modal[aria-label="Remove Lato · Google Fonts?"]').wait_for(
        timeout=CHANGED_WITHIN
    )


@when("I remove it")
def _remove_it(world):
    page = settings_page(world).page
    page.locator("[data-testid=removal-confirm]").click()
    expect(page.get_by_text("Collection removed.")).to_be_visible(timeout=CHANGED_WITHIN)


# -------------------------------------------------------------------------------------------------------------- thens
@then('an editor of "report" who opens Fonts… sees no Get and no "Get all"')
def _no_get(world):
    """The switch is off on the server: the Fonts… that was open has no button that gets a font any more (their names
    start with "Get"), without being opened again, and neither has one opened now. Then, as a control, the switch on
    again: the open dialog has its three Get buttons and Get all back."""
    assert studio(world).admin("GET", "/api/admin/fonts", b"")["getting"]["on"] is False
    dialog = world.ann.page.locator(FONTS_DIALOG)
    gets = dialog.get_by_role("button", name=re.compile(r"^Get\b"))
    expect(gets).to_have_count(0)
    dialog.locator('.buttons .btn:text-is("Close")').click()
    dialog = open_fonts_dialog(world.ann)
    expect(dialog.locator(f'tr[data-font="{ASKED_FOR[0]}"]')).to_be_visible()
    expect(gets).to_have_count(0)
    studio(world).admin("PATCH", "/api/admin/fonts/getting", {"on": True})
    expect(gets).to_have_count(4)


@then("it says how much fonts got from font sources take, of 2 GB")
def _space_of_2_gb(world):
    line = settings_page(world).fonts().locator("[data-testid=got-space]")
    expect(line).to_have_text(re.compile(r"^Fonts got from font sources: \d+(\.\d)? MB of 2 GB$"))
    assert not line.inner_text().endswith(": 0 MB of 2 GB"), "Lato and Lora take some space"


@then('"Lato · Google Fonts" is a collection that says it was got on request, its licence and "Anywhere"')
def _got_card(world):
    card = settings_page(world).card("Lato · Google Fonts")
    expect(card).to_contain_text(f"Got on request, {GOT_ON}.")
    expect(card).to_contain_text("1 family · OFL-1.1")
    expect(card).to_contain_text("Anywhere")
    expect(card).to_contain_text("from google/fonts@3be84ec")


@then("it names no document and no person")
def _names_nobody(world):
    said = settings_page(world).card("Lato · Google Fonts").inner_text()
    for name in (world.ann.document, "Ann", ADMIN, "Added by"):
        assert name not in said, f"the card names {name!r}: {said!r}"


@then(parsers.parse('the space line says "of {limit}"'))
def _space_says(world, limit):
    expect(settings_page(world).fonts().locator("[data-testid=got-space]")).to_have_text(
        re.compile(rf" of {re.escape(limit)}$")
    )


@then("the dialog says 1 document open now asks for Lato and will show it in a stand-in")
def _dialog_counts(world):
    words = settings_page(world).page.locator("[data-testid=removal-words]")
    expect(words).to_contain_text("1 document open now asks for Lato: it will show a stand-in instead")
    expect(words).to_contain_text("Its text is not changed.")


@then("it says which files are deleted from the server's disk, with their copies for browsers")
def _dialog_files(world):
    deleted = settings_page(world).page.locator("[data-testid=removal-deleted]")
    expect(deleted).to_have_text(
        re.compile(r"^Deleted from the server's disk: 1 font file \(\d+(\.\d)? MB\) and their copies for browsers\.$")
    )


@then("Cancel has the focus")
def _cancel_focused(world):
    expect(settings_page(world).page.locator("[data-testid=removal-cancel]")).to_be_focused()


@then("Studio server no longer has Lato, nor any copy of it for browsers")
def _lato_gone(world):
    assert "Lato" not in served_families(world)
    assert not list((studio(world).folder / "state" / "fonts").glob("lato-*"))
    assert not any(path.exists() for path in world.lato_copies)  # type: ignore[attr-defined]


@then('"report" shows Lato missing, with Get')
def _report_missing(world):
    """Missing again, in the document's own Fonts…, and Get on its row again (D1804)."""
    dialog = open_fonts_dialog(world.ann)
    row = dialog.locator('tr[data-font="Lato"]')
    status = row.locator("[data-testid=font-status]")
    eventually(lambda: _assert(status.inner_text().strip() == "✗ Missing"), page=world.ann.page)
    expect(row.get_by_role("button", name="Get Lato from Google Fonts")).to_be_visible()


def _assert(condition: bool) -> None:
    assert condition
