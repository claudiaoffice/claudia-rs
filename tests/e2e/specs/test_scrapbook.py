"""The scrapbook panel: steps of ``claudiaoffice-log/specs/workflow/scrapbook.feature`` (E16.7, D1117, D1120, D2101).

The panel is the same in every app, so the scenarios run on the server of all three. A step that has no code yet skips
its scenario, with its words (specs/README.md): pinning and sharing come with their slices.
"""

from __future__ import annotations

import base64

import pytest
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/workflow/scrapbook.feature")

PANEL = "[data-testid=scrapbook-panel]"
SEARCH = "[data-testid=search-panel]"
DOCK = "[data-region=panel]"
ROW = "[data-testid=scrapbook-row]"
# a picture of one pixel
PNG = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="
)


@pytest.fixture
def world(suite_world: World) -> World:
    """The scrapbook is in every app: every scenario of this file runs on the server of all three."""
    return suite_world


# -- helpers -------------------------------------------------------------------------------------------------------
def box(person: Person, selector: str) -> dict:
    found = person.page.locator(selector).first.bounding_box()
    assert found, f"{selector} is not on the screen"
    return found


def close_to(a: float, b: float, by: float = 1.5) -> bool:
    return abs(a - b) <= by


def assert_over_dock(person: Person, selector: str) -> None:
    def check():
        panel, dock = box(person, selector), box(person, DOCK)
        assert close_to(panel["x"], dock["x"]) and close_to(panel["width"], dock["width"]), (panel, dock)
        assert close_to(panel["y"], dock["y"]) and close_to(panel["y"] + panel["height"], dock["y"] + dock["height"]), (
            panel,
            dock,
        )

    eventually(check)


def view_switch(person: Person, label: str):
    """A switch of the open View menu (History & Chat, Scrapbook): a ``menuitemcheckbox``, its label after the tick."""
    page = person.page
    return page.locator(".menus .drop [role=menuitemcheckbox]", has=page.locator(".label", has_text=label)).first


def choose_scrapbook(person: Person) -> None:
    """View ▸ Scrapbook."""
    person.page.click('.menus .title:text-is("View")')
    view_switch(person, "Scrapbook").click()


def open_scrapbook(person: Person) -> None:
    if person.page.locator(PANEL).count() == 0:
        choose_scrapbook(person)
    person.page.locator(PANEL).wait_for()


def rows(person: Person, folder: str = "Inbox") -> list[str]:
    section = person.page.locator(f'{PANEL} section[data-folder="{folder}"]')
    return [t.strip() for t in section.locator(f"{ROW} .title").all_inner_texts()]


def jot(person: Person, text: str) -> None:
    open_scrapbook(person)
    field = person.page.locator("[data-testid=scrapbook-jot]")
    field.fill(text)
    field.press("Enter")
    eventually(lambda: _assert(text.split("\n")[0] in rows(person), rows(person)))


def row(person: Person, text: str):
    return person.page.locator(f"{PANEL} {ROW}", has_text=text).first


def _assert(ok: bool, what) -> None:
    assert ok, what


# -- the document and its people -------------------------------------------------------------------------------------
@given(parsers.parse("a new {app} document in which I am Ann, an owner"))
def _new(world: World, app: str):
    world.join("Ann", app).create()


@given("a new composes document in which I am Ann, an owner, and Ben is an editor")
def _with_ben(world: World):
    world.join("Ann", "composes").create()
    world.ann.share(world.join("Ben"), "editor")


@given("a new composes document in which I am Ann, an owner, and Vera is a viewer")
def _with_vera(world: World):
    world.join("Ann", "composes").create()
    world.ann.share(world.join("Vera"), "viewer")


@given("the scrapbook panel is open")
def _panel_open(world: World):
    open_scrapbook(world.ann)


@given(parsers.re(r'I have jotted "(?P<text>[^"]+)"$'))
def _jotted(world: World, text: str):
    jot(world.ann, text)


@given(parsers.parse('I have jotted "{one}" and "{two}"'))
def _jotted_two(world: World, one: str, two: str):
    jot(world.ann, one)
    jot(world.ann, two)


@given("I have jotted a note of three paragraphs")
def _jotted_long(world: World):
    open_scrapbook(world.ann)
    field = world.ann.page.locator("[data-testid=scrapbook-jot]")
    field.fill("First paragraph of the note\n\nSecond paragraph\n\nThird paragraph")
    field.press("Enter")
    eventually(lambda: _assert("First paragraph of the note" in rows(world.ann), rows(world.ann)))


@given(parsers.parse('my folder "{folder}" holds "{text}"'))
def _folder_holds(world: World, folder: str, text: str):
    jot(world.ann, text)
    _make_folder(world, folder)
    _move(world, text, folder)


# -- opening and closing ---------------------------------------------------------------------------------------------
@when("I choose View ▸ Scrapbook")
def _choose(world: World):
    choose_scrapbook(world.ann)


@when("I press Ctrl+Shift+Alt+6")
def _key(world: World):
    world.ann.page.keyboard.press("Control+Shift+Alt+Digit6")


@when("I press Ctrl+Shift+Alt+6 again and then Esc")
def _key_and_esc(world: World):
    page = world.ann.page
    page.keyboard.press("Control+Shift+Alt+Digit6")
    page.locator(PANEL).wait_for()
    page.keyboard.press("Escape")


@then("the scrapbook panel lies over History & Chat, as wide as it")
def _over_dock(world: World):
    assert_over_dock(world.ann, PANEL)


@then("the page of the document is not covered")
def _page_free(world: World):
    panel, document = box(world.ann, PANEL), box(world.ann, "main.document")
    assert document["x"] + document["width"] <= panel["x"] + 1.5, (panel, document)


@then("the panel shows the Inbox, which is empty")
def _inbox_empty(world: World):
    eventually(lambda: _assert(rows(world.ann) == [], rows(world.ann)))
    world.ann.page.locator(f'{PANEL} section[data-folder="Inbox"] .empty').wait_for()


@then("the scrapbook panel is closed and History & Chat shows as before")
def _closed_dock_back(world: World):
    world.ann.page.locator(PANEL).wait_for(state="detached")
    assert world.ann.page.locator(DOCK).is_visible()


@then("the scrapbook panel is closed")
def _closed(world: World):
    world.ann.page.locator(PANEL).wait_for(state="detached")


@when("Vera opens the document and opens the View menu")
def _vera_view(world: World):
    vera = world.people["Vera"]
    vera.open()
    vera.wait_until_open()
    vera.page.click('.menus .title:text-is("View")')


@then("there is no Scrapbook entry in it")
def _no_entry(world: World):
    vera = world.people["Vera"]
    view_switch(vera, "History & Chat").wait_for()
    assert view_switch(vera, "Scrapbook").count() == 0
    vera.page.keyboard.press("Escape")


@then("Ctrl+Shift+Alt+6 does nothing for Vera")
def _vera_key(world: World):
    page = world.people["Vera"].page
    page.keyboard.press("Control+Shift+Alt+Digit6")
    page.wait_for_timeout(500)
    assert page.locator(PANEL).count() == 0


@when("I drag the panel by its grip to the left of the page")
def _drag(world: World):
    page = world.ann.page
    header = box(world.ann, f"{PANEL} header")
    page.mouse.move(header["x"] + 20, header["y"] + header["height"] / 2)
    page.mouse.down()
    page.mouse.move(120, header["y"] + 40, steps=8)
    page.mouse.up()
    world.moved_to = box(world.ann, PANEL)


@when("I close the panel and open it again")
def _close_open(world: World):
    page = world.ann.page
    page.locator(f'{PANEL} button[aria-label="Close"]').click()
    page.locator(PANEL).wait_for(state="detached")
    open_scrapbook(world.ann)


@then("the scrapbook panel is where I put it")
def _where_put(world: World):
    now, then_ = box(world.ann, PANEL), world.moved_to
    assert close_to(now["x"], then_["x"]) and close_to(now["y"], then_["y"]), (now, then_)


# -- with Search & replace -------------------------------------------------------------------------------------------
@when("I press Ctrl+F")
def _ctrl_f(world: World):
    world.ann.page.locator("main.document").click(position={"x": 30, "y": 30})
    world.ann.page.keyboard.press("Control+f")
    world.ann.page.locator(SEARCH).wait_for()


@then("the Search & replace panel lies over History & Chat, as wide as it")
def _search_over_dock(world: World):
    assert_over_dock(world.ann, SEARCH)


def _layer(person: Person, selector: str) -> int:
    return int(person.page.locator(selector).evaluate("e => Number(getComputedStyle(e).zIndex)"))


@then("the Search & replace panel lies on top of the scrapbook, 24 px to the left and down")
def _search_on_top(world: World):
    def check():
        search, scrap = box(world.ann, SEARCH), box(world.ann, PANEL)
        assert close_to(search["x"], scrap["x"] - 24) and close_to(search["y"], scrap["y"] + 24), (search, scrap)
        assert _layer(world.ann, SEARCH) > _layer(world.ann, PANEL)

    eventually(check)


@then("the edge of the scrapbook panel shows beside it")
def _edge_shows(world: World):
    search, scrap = box(world.ann, SEARCH), box(world.ann, PANEL)
    assert scrap["x"] + scrap["width"] > search["x"] + search["width"] + 20, (search, scrap)


@when("I click the edge of the scrapbook panel")
def _click_edge(world: World):
    scrap = box(world.ann, PANEL)
    world.ann.page.mouse.click(scrap["x"] + scrap["width"] - 10, scrap["y"] + scrap["height"] / 2)


@then("the scrapbook panel is on top")
def _scrap_on_top(world: World):
    eventually(lambda: _assert(_layer(world.ann, PANEL) > _layer(world.ann, SEARCH), "the scrapbook is under"))


# -- notes -------------------------------------------------------------------------------------------------------
@when(parsers.parse('I press Ctrl+Alt+J, type "{text}" and press Enter'))
def _jot_key(world: World, text: str):
    page = world.ann.page
    page.keyboard.press("Control+Alt+j")
    field = page.locator("[data-testid=scrapbook-jot]")
    eventually(lambda: _assert(field.evaluate("e => e === document.activeElement"), "the jot field has no focus"))
    page.keyboard.type(text)
    page.keyboard.press("Enter")


@when(parsers.parse('I type "{text}" into the jot field and press Enter'))
def _jot_field(world: World, text: str):
    field = world.ann.page.locator("[data-testid=scrapbook-jot]")
    field.fill(text)
    field.press("Enter")


@then(parsers.parse('my Inbox shows the note "{text}"'))
def _inbox_shows(world: World, text: str):
    eventually(lambda: _assert(text in rows(world.ann), rows(world.ann)))


@then("Ben's scrapbook is empty")
def _ben_empty(world: World):
    ben = world.people["Ben"]
    ben.open()
    ben.wait_until_open()
    open_scrapbook(ben)
    eventually(lambda: _assert(rows(ben) == [], rows(ben)))


@then("nothing about the note is in the history or the chat")
def _nothing_shared(world: World):
    text = "Is 11 % weather-corrected?"
    for person in world.people.values():
        assert all(text not in str(event) for event in person.events), f"{person.name} was sent the note"
        assert text not in person.page.locator(DOCK).inner_text(), f"{person.name}'s History & Chat shows the note"


@when("I close the document and open it again with my password")
def _reopen(world: World):
    world.ann.reopen()


@when("I open the scrapbook")
def _open_it(world: World):
    open_scrapbook(world.ann)


@when("I drop a picture file onto the panel")
def _drop(world: World):
    page = world.ann.page
    data = base64.b64encode(PNG).decode()
    transfer = page.evaluate_handle(
        """(data) => {
          const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0))
          const t = new DataTransfer()
          t.items.add(new File([bytes], 'red.png', { type: 'image/png' }))
          return t
        }""",
        data,
    )
    page.locator(PANEL).dispatch_event("drop", {"dataTransfer": transfer})


@then("my Inbox shows a picture note with that picture")
def _picture_note(world: World):
    page = world.ann.page
    eventually(lambda: _assert(rows(world.ann) == ["Picture"], rows(world.ann)))
    row(world.ann, "Picture").click()
    page.locator("[data-testid=scrapbook-card] img").wait_for()


@then("the Media folder shows it too")
def _media_too(world: World):
    page = world.ann.page
    page.locator(f'{PANEL} section[data-folder="Media"] .toggle').click()
    eventually(lambda: _assert(rows(world.ann, "Media") == ["Picture"], rows(world.ann, "Media")))


@when("I click the note in the scrapbook")
def _click_note(world: World):
    row(world.ann, "First paragraph of the note").click()


@then("the note opens into a card that shows all three paragraphs and when I made it")
def _card(world: World):
    card = world.ann.page.locator("[data-testid=scrapbook-card]")
    text = card.locator("textarea").input_value()
    assert all(p in text for p in ("First paragraph", "Second paragraph", "Third paragraph")), text
    assert "Made" in card.inner_text()


@then("no other note is open")
def _one_card(world: World):
    assert world.ann.page.locator("[data-testid=scrapbook-card]").count() == 1


@when(parsers.parse('I open "{text}" and change its text to "{new}"'))
def _edit(world: World, text: str, new: str):
    row(world.ann, text).click()
    area = world.ann.page.locator("[data-testid=scrapbook-card] textarea")
    area.fill(new)
    world.ann.page.locator(f"{PANEL} header h2").click()  # the text is kept when it loses the focus
    eventually(lambda: _assert(new in rows(world.ann), rows(world.ann)))


@when(parsers.parse('I remove "{text}"'))
def _remove(world: World, text: str):
    page = world.ann.page
    if (
        page.locator("[data-testid=scrapbook-card]").count() == 0
        or text not in page.locator("[data-testid=scrapbook-card] textarea").input_value()
    ):
        row(world.ann, text).click()
    page.locator("[data-testid=scrapbook-card]").get_by_role("button", name="Remove").click()
    eventually(lambda: _assert(text not in rows(world.ann), rows(world.ann)))


@then(parsers.parse('my Inbox shows only "{text}"'))
def _only(world: World, text: str):
    eventually(lambda: _assert(rows(world.ann) == [text], rows(world.ann)))


@when(parsers.parse('I type "{text}" into the scrapbook\'s search field'))
def _search_field(world: World, text: str):
    world.ann.page.locator("[data-testid=scrapbook-search]").fill(text)


@then(parsers.parse('the scrapbook shows only "{text}"'))
def _shows_only(world: World, text: str):
    found = lambda: [t.strip() for t in world.ann.page.locator(f"{PANEL} {ROW} .title").all_inner_texts()]  # noqa: E731
    eventually(lambda: _assert(found() == [text], found()))


# -- folders -----------------------------------------------------------------------------------------------------
@when(parsers.parse('I make a folder "{name}"'))
def _make_folder(world: World, name: str):
    page = world.ann.page
    page.locator(PANEL).get_by_role("button", name="+ New folder").click()
    field = page.locator(f"{PANEL} .naming input")
    field.fill(name)
    field.press("Enter")
    page.locator(f'{PANEL} section[data-folder="{name}"]').wait_for()


@when(parsers.parse('I move "{text}" into "{folder}"'))
def _move(world: World, text: str, folder: str):
    page = world.ann.page
    row(world.ann, text).click()
    page.locator("[data-testid=scrapbook-card] select").select_option(label=folder)
    page.locator(f'{PANEL} section[data-folder="{folder}"]').locator(ROW, has_text=text).wait_for()


@then(parsers.parse('"{folder}" shows "{text}"'))
def _folder_shows(world: World, folder: str, text: str):
    eventually(lambda: _assert(text in rows(world.ann, folder), rows(world.ann, folder)))


@then("my Inbox is empty")
def _inbox_now_empty(world: World):
    eventually(lambda: _assert(rows(world.ann) == [], rows(world.ann)))


@when(parsers.parse('I remove the folder "{name}"'))
def _remove_folder(world: World, name: str):
    page = world.ann.page
    page.locator(PANEL).get_by_role("button", name=f"Folder {name}").click()
    page.get_by_role("menuitem", name="Remove folder").click()
    page.locator(f'{PANEL} section[data-folder="{name}"]').wait_for(state="detached")


@then(parsers.parse('my Inbox shows "{text}"'))
def _inbox_has(world: World, text: str):
    eventually(lambda: _assert(text in rows(world.ann), rows(world.ann)))
