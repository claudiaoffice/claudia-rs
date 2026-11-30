"""Format ▸ Style ▸ Fonts… and the notice on opening: the steps of
``claudiaoffice-log/specs/fonts/fonts-in-this-document.feature`` (E3.13 slice i; D1051–D1055).

The scenarios need a server of all three apps whose fonts can change while it runs: the world of the mock-up has a
font in *another version* (Liberation Serif), which a document only has when the server got a newer file of a family
after the document pinned the older one. So this file starts its own server, with an administrator, and Liberation
Serif 2.1.3 in an operator's folder; after each import the administrator adds a newer file of it through Server
settings ▸ Fonts (the HTTP routes the page uses), as an administrator would.

``report.docx`` is made here: its built-in styles ask for Inter (Normal), Fraunces (Title), Calibri (Heading 1) and
Liberation Serif (Heading 2). The Word importer takes only the styles Claudia has (the file's own "Footer" would be
lost, CODE-111 in the slice i report), so the step gives the document the Footer style the file has, set in Segoe UI,
the way a person does it: one style command through the document's own connection.
"""

from __future__ import annotations

import io
import itertools
import json
import os
import re
import tempfile
import urllib.request
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import BUILT, NOT_BUILT, Person, World, eventually, looked_after
from docx import Document as WordDocument
from docx.oxml.ns import qn
from live import server
from pytest_bdd import given, parsers, scenarios, then, when
from websockets.sync.client import connect

from claudia_core import CreateStyle, StyleDef, encode
from claudia_fonts.testing import make_font

scenarios("../../../claudiaoffice-log/specs/fonts/fonts-in-this-document.feature")

ADMIN, ADMIN_PASSWORD = "root", "Root has a password 1"
DIALOG = '.modal[aria-label="Fonts in this document"]'
_versions = itertools.count(1)
_documents = itertools.count(1)


class FontsServer:
    """A server of every app with an administrator, and Liberation Serif in an operator's folder."""

    def __init__(self, folder: Path, url: str):
        self.folder = folder
        self.url = url
        self.token: str | None = None

    def call(self, method: str, path: str, body: bytes | None = None, headers: dict | None = None) -> dict:
        request = urllib.request.Request(self.url + path, data=body, headers=headers or {}, method=method)
        with urllib.request.urlopen(request, timeout=60) as answer:
            raw = answer.read()
        return json.loads(raw) if raw else {}

    def admin(self, method: str, path: str, body: dict | bytes, **headers: str) -> dict:
        if self.token is None:
            login = json.dumps({"name": ADMIN, "password": ADMIN_PASSWORD}).encode()
            self.token = self.call("POST", "/api/admin/login", login, {"content-type": "application/json"})["token"]
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        kind = "application/octet-stream" if isinstance(body, bytes) else "application/json"
        return self.call(method, path, data, {"authorization": f"Bearer {self.token}", "content-type": kind, **headers})

    def newer_liberation_serif(self) -> None:
        """Server settings ▸ Fonts ▸ Add fonts…: a newer file of Liberation Serif, which replaces the one before."""
        n = next(_versions)
        font = make_font(self.folder / f"LiberationSerif-{n}.ttf", "Liberation Serif", version=f"2.1.{3 + n}")
        held = self.admin("POST", "/api/admin/fonts/files", font.read_bytes(), **{"x-claudia-name": font.name})
        self.admin(
            "POST",
            "/api/admin/fonts/collections",
            {"name": f"liberation-{n:04}", "licence": "OFL-1.1", "may_go": "anywhere", "files": [held["token"]]},
        )


@pytest.fixture(scope="module")
def fonts_server() -> Iterator[FontsServer]:
    if NOT_BUILT:
        pytest.skip(NOT_BUILT)
    with tempfile.TemporaryDirectory(prefix="claudia-fonts-") as folder:
        root = Path(folder)
        shelf = root / "operator" / "liberation"
        shelf.mkdir(parents=True)
        (shelf / "collection.json").write_text(
            json.dumps({"format": 1, "name": "liberation", "licence": "OFL-1.1", "redistributable": True})
        )
        make_font(shelf / "LiberationSerif-Regular.ttf", "Liberation Serif", version="2.1.3")
        put_administrators(root / "state")
        with server(root, "--fonts", str(root / "operator"), "--web", str(BUILT)) as running:
            yield FontsServer(root, running.url)


@pytest.fixture
def world(browser, fonts_server, request) -> Iterator[World]:
    made = World(browser, fonts_server.url)
    made.fonts_server = fonts_server  # type: ignore[attr-defined]
    yield from looked_after(made, request)


def put_administrators(state: Path) -> None:
    """The administrator, saved in ``state`` as a server saves it (cheap hashing: a test fixture)."""
    from claudia_server.admin import AdminDirectory
    from claudia_server.server_settings import save_admins

    admins = AdminDirectory(cost=2**10)
    admins.add(ADMIN, ADMIN_PASSWORD, added="2026-11-30T00:00:00Z")
    save_admins(state, admins)


def report_docx() -> bytes:
    """A Word file whose built-in styles ask for the fonts of the report, by name and not by the theme."""
    document = WordDocument()
    for style, font in (("Normal", "Inter"), ("Title", "Fraunces"), ("Heading 1", "Calibri")):
        _set_font(document.styles[style], font)
    _set_font(document.styles["Heading 2"], "Liberation Serif")
    document.add_paragraph("Report", style="Title")
    document.add_paragraph("What happened this year.")
    out = io.BytesIO()
    document.save(out)
    return out.getvalue()


def _set_font(style, font: str) -> None:
    fonts = style.element.get_or_add_rPr().get_or_add_rFonts()
    for theme in ("w:asciiTheme", "w:hAnsiTheme", "w:eastAsiaTheme", "w:cstheme"):
        fonts.attrib.pop(qn(theme), None)
    style.font.name = font


def add_style(person: Person, style_id: str, name: str, *, font: str | None = None) -> None:
    """A style made by ``person`` through the document's own connection, based on Body text."""
    css = {"font-family": font} if font else {}
    url = f"{person.url.replace('http', 'ws', 1)}/api/{person.app}/docs/{person.document}/ws"
    with connect(url, open_timeout=30) as ws:
        for n, (method, params) in enumerate(
            [
                ("hello", {"user": person.name.lower(), "password": person.password}),
                ("apply", {"command": encode(CreateStyle(StyleDef(style_id, name, "", "body", css)))}),
            ],
            start=1,
        ):
            ws.send(json.dumps({"id": n, "method": method, "params": params}))
            while (answer := json.loads(ws.recv(timeout=60))).get("id") != n:
                pass
            assert answer.get("ok"), f"{method} was refused: {answer}"


def owner_of_new(world: World, app: str) -> Person:
    owner = Person(world.browser, world.url, f"fonts-{app}-{next(_documents)}-{os.getpid()}", "Ann", app)
    world.people[f"Ann {app}"] = owner
    owner.create()
    return owner


def joining(world: World, owner: Person, name: str, role: str) -> Person:
    person = Person(world.browser, world.url, owner.document, name, owner.app)
    world.people[name] = person
    owner.share(person, role)
    person.open()
    person.wait_until_open()
    return person


def dialog(world: World):
    return world.actor.page.locator(DIALOG)


def line(world: World, family: str):
    return dialog(world).locator(f'tr[data-font="{family}"]')


# ---------------------------------------------------------------------------------------------------------- background
@given('"Studio server" has Inter and Fraunces, and has neither Calibri nor Segoe UI')
def _studio_server(world):
    families = {font["family"] for font in world.fonts_server.call("GET", "/api/fonts")["fonts"]}
    assert {"Inter", "Fraunces"} <= families
    assert not {"Calibri", "Segoe UI"} & families


@given(
    parsers.parse(
        'the document "{name}" was imported from report.docx, whose styles ask for Fraunces, Inter, Calibri and '
        "Segoe UI"
    )
)
def _imported(world, name, tmp_path):
    ann = Person(world.browser, world.url, f"{name}-{next(_documents)}-{os.getpid()}", "Ann", "composes")
    world.people["Ann"] = ann
    world.me = world.actor = ann
    target = tmp_path / "report.docx"
    target.write_bytes(report_docx())
    ann.page.goto(world.url + "/", wait_until="domcontentloaded")
    ann.page.set_input_files("input[type=file]", str(target))
    ann.page.locator("input[name=import-name]").wait_for(timeout=20000)
    ann.finish_import()
    ann.wait_until_open(timeout=30000)
    add_style(ann, "footer", "Footer", font="'Segoe UI', sans-serif")
    world.fonts_server.newer_liberation_serif()  # the document was written with the file before


# ----------------------------------------------------------------------------------------------------------- the way in
@given(parsers.parse("I am {role} of a {app} document"))
def _role_of(world, role, app):
    if role == "the owner" and app == "composes":
        return  # the report
    owner = owner_of_new(world, app)
    people = {"the owner": None, "an editor": ("Ben", "editor"), "a viewer": ("Vera", "viewer")}
    joins = people[role]
    world.actor = owner if joins is None else joining(world, owner, *joins)


@given(parsers.parse('I am the owner of "{name}"'))
def _owner_of_report(world, name):
    world.actor = world.ann


@given(parsers.parse('I am an editor of "{name}" and "Footer" sets Segoe UI'))
def _editor_of_report(world, name):
    world.actor = joining(world, world.ann, "Ben", "editor")


@given(parsers.parse('I am a viewer of "{name}"'))
def _viewer_of_report(world, name):
    world.actor = joining(world, world.ann, "Vera", "viewer")


@given("a document whose styles ask for Inter and Fraunces only")
def _plain_document(world):
    world.actor = owner_of_new(world, "composes")


@given("a document whose only font that is not as written is Calibri, shown in Carlito")
def _calibri_only(world):
    world.actor = owner_of_new(world, "composes")
    add_style(world.actor, "table-text", "Table text", font="Calibri, sans-serif")


@given('"Body text" sets Inter and "List" and "Caption" are based on "Body text"')
def _list_and_caption(world):
    world.actor = world.ann
    add_style(world.ann, "list", "List")
    add_style(world.ann, "caption", "Caption")


@when("I open Format, then Style")
def _open_style_menu(world):
    page = world.actor.page
    page.click('.menus .title:text-is("Format")')
    world.actor.menu_item("Style").hover()


@then("it offers Apply…, Edit…, All Styles… and Fonts…, and Fonts… shows Ctrl+Shift+F")
def _style_submenu(world):
    person = world.actor
    # A viewer's menus leave out what changes the document (D1600): Apply…, Edit… and All Styles… are not there for
    # her, so the line is read as "the entries that fit, and Fonts…" (a question for the owner in the slice i report).
    fits = person.name != "Vera"
    for label in ("Apply…", "Edit…", "All Styles…"):
        assert person.menu_item(label).is_visible() is fits, label
    assert person.menu_item("Fonts…").is_visible()
    assert "Ctrl+Shift+F" in person.menu_item("Fonts…").inner_text()
    person.page.keyboard.press("Escape")
    person.page.keyboard.press("Escape")


@when("I press Ctrl+Shift+F")
def _press_key(world):
    page = world.actor.page
    page.locator(".menus .drop").first.wait_for(state="hidden")
    page.keyboard.press("Control+Shift+F")


@then('the dialog "Fonts in this document" opens')
def _dialog_opens(world):
    dialog(world).wait_for(timeout=10000)
    assert dialog(world).get_attribute("open") is not None


# ------------------------------------------------------------------------------------------------------------- the list
@when("I open Fonts…")
def _open_fonts(world):
    world.actor.menu("Format", "Style", "Fonts…")
    dialog(world).locator("[data-testid=fonts-list]").wait_for(timeout=10000)


@then(parsers.parse('the line of {family} says "{status}" and "{shown}"'))
def _line_says(world, family, status, shown):
    row = line(world, family)
    assert row.locator("[data-testid=font-status]").inner_text().strip() == status
    assert row.locator("[data-testid=font-shown]").inner_text().strip() == shown


@then("the first thing in the dialog is one sentence that counts the fonts that are not as written")
def _first_sentence(world):
    first = dialog(world).locator("header.bar + *")
    assert first.get_attribute("data-testid") == "fonts-sentence"
    said = first.inner_text().strip()
    rows = dialog(world).locator("tbody tr[data-font]")
    statuses = [r.locator("[data-testid=font-status]").inner_text().strip()[2:] for r in rows.all()]
    off = [s for s in statuses if s not in ("As written", "Kept")]
    assert said.startswith(f"{len(off)} of {rows.count()} fonts are not as written:"), said
    assert said.count(".") == 1 and said.endswith("."), "one sentence"
    world.said = said


@then("it names the styles' purposes (the footer) and not cells or pages")
def _names_purposes(world):
    assert "Footer (Segoe UI, missing)" in world.said
    assert "cell" not in world.said.lower() and "page" not in world.said.lower()


@then("it says that a stand-in with the same widths keeps the line breaks")
def _stand_in_keeps_breaks(world):
    assert "Calibri is drawn in Carlito, which has the same widths, so the lines break the same" in world.said


@when("I open Fonts… and open the list of styles of Inter")
def _open_used_by(world):
    _open_fonts(world)
    line(world, "Inter").locator("[data-testid=used-by-toggle]").click()


@then("it names Body text, List and Caption, and says Body text sets it and the others inherit it")
def _used_by_names(world):
    uses = dialog(world).locator("[data-testid=used-by] li")
    said = {li.locator("button").inner_text().strip(): li.locator(".how").inner_text().strip() for li in uses.all()}
    assert said["Body text"] == "sets Inter"
    assert said["List"] == "based on Body text"
    assert said["Caption"] == "based on Body text"


@when(parsers.parse('I follow the name "{name}"'))
def _follow(world, name):
    dialog(world).locator("[data-testid=used-by] button", has_text=name).click()


@then(parsers.parse("Edit… opens for the style {name}"))
def _edit_opens(world, name):
    pane = world.actor.page.locator(f'.modal [data-testid=style-editor-pane][aria-label="Edit {name}"]')
    pane.wait_for(timeout=10000)


@then("I see every font with its status")
def _every_font(world):
    statuses = [s.strip() for s in dialog(world).locator("[data-testid=font-status]").all_inner_texts()]
    assert len(statuses) == 5 and all(s[2:] for s in statuses), statuses


@then("there is no Replace…, no Add font…, no Add to server… and no checkbox I can change")
def _nothing_to_change(world):
    changes = re.compile("Replace|Add font|Add to server|Use this version")
    assert dialog(world).locator("button", has_text=changes).count() == 0
    assert dialog(world).locator("input[type=checkbox]").count() == 0


@then("the sentence says all fonts are as written, and no line has a button except the checkbox")
def _all_as_written(world):
    said = dialog(world).locator("[data-testid=fonts-sentence]").inner_text().strip()
    assert re.fullmatch(r"All \d+ fonts are as written\.", said), said
    assert dialog(world).locator("tbody button:not([data-testid=used-by-toggle])").count() == 0
    assert dialog(world).locator("[data-testid=keep-server-fonts]").count() == 1


# ------------------------------------------------------------------------------------------------------------- Replace…
@when("I open Fonts…, choose Replace… on Segoe UI and pick Inter")
def _replace(world):
    _open_fonts(world)
    line(world, "Segoe UI").locator("[data-testid=replace-font]").click()
    chooser = world.actor.page.locator('.modal[aria-label="Replace Segoe UI with…"]')
    chooser.locator('label[data-font="Inter"]').click()
    chooser.locator("[data-testid=replace-confirm]").click()
    chooser.wait_for(state="detached")


@when(parsers.parse('I choose Replace… on Segoe UI and type "{name}"'))
def _replace_typed(world, name):
    _open_fonts(world)
    line(world, "Segoe UI").locator("[data-testid=replace-font]").click()
    chooser = world.actor.page.locator('.modal[aria-label="Replace Segoe UI with…"]')
    chooser.locator("[data-testid=replace-name]").fill(name)
    chooser.locator("[data-testid=replace-confirm]").click()
    chooser.wait_for(state="detached")


@then(parsers.parse('the document asks for "{name}" and its line says missing'))
def _asks_for(world, name):
    status = line(world, name).locator("[data-testid=font-status]")
    status.wait_for(timeout=10000)
    assert status.inner_text().strip() == "✗ Missing"


@then("the line of Segoe UI is gone and Inter is used by Footer as well")
def _segoe_gone(world):
    eventually(lambda: _assert(line(world, "Segoe UI").count() == 0), page=world.actor.page)
    line(world, "Inter").locator("[data-testid=used-by-toggle]").click()
    assert dialog(world).locator("[data-testid=used-by] li", has_text="Footer").count() == 1


@then(parsers.parse('the history has one entry "{summary}"'))
def _history_entry(world, summary):
    page = world.actor.page
    entries = page.locator(".entry .what")

    def once() -> None:
        assert [e.inner_text().strip() for e in entries.all()].count(summary) == 1

    eventually(once, page=page)


@when("I undo")
def _undo(world):
    page = world.actor.page
    page.keyboard.press("Escape")
    dialog(world).wait_for(state="detached")
    world.actor.menu("Edit", "Undo")


@then("the line of Segoe UI is back, as missing")
def _segoe_back(world):
    _open_fonts(world)
    row = line(world, "Segoe UI")
    eventually(lambda: _assert(row.count() == 1), page=world.actor.page)
    assert row.locator("[data-testid=font-status]").inner_text().strip() == "✗ Missing"


# ----------------------------------------------------------------------------------------------------------- the notice
@when(parsers.parse('I open "{name}"'))
def _open_report(world, name):
    world.ann.reopen()


@then("under the header bar a notice says Segoe UI is missing and Liberation Serif is another version")
def _notice(world):
    notice = world.ann.page.locator("header.top [data-testid=font-notice]")
    notice.wait_for(timeout=10000)
    said = notice.inner_text()
    assert "Segoe UI is missing" in said and "Liberation Serif is another version" in said, said


@when("I open it")
def _open_it(world):
    world.actor.reopen()


@then("no notice is shown")
@then("no notice is shown to me")
def _no_notice(world):
    page = world.actor.page
    page.wait_for_timeout(1500)  # the notice asks for the fonts once the document is open
    assert page.locator("[data-testid=font-notice]").count() == 0


@given("the notice is shown")
def _notice_shown(world):
    world.actor = world.ann
    world.ann.reopen()
    world.ann.page.locator("[data-testid=font-notice]").wait_for(timeout=10000)


@when("I press Dismiss and open the document again")
def _dismiss(world):
    page = world.ann.page
    page.locator("[data-testid=font-notice] button", has_text="Dismiss").click()
    world.ann.reopen()


@then("another person who opens it sees it")
def _another_sees_it(world):
    ben = joining(world, world.ann, "Ben", "editor")
    ben.page.locator("[data-testid=font-notice]").wait_for(timeout=10000)


@when("I press Fonts… in the notice")
def _notice_fonts(world):
    world.ann.page.locator("[data-testid=font-notice] button", has_text="Fonts…").click()


def _assert(condition) -> None:
    assert condition
