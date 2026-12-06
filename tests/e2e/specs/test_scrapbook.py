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


# -- places --------------------------------------------------------------------------------------------------------
TEXT = "[data-testid=text]"
#: Select ``word`` in the text, as a person dragging over it would: the page's selection, which the editor takes over.
SELECT_WORD = """word => {
    const text = document.querySelector('[data-testid=text]')
    const walk = document.createTreeWalker(text, NodeFilter.SHOW_TEXT)
    for (let n = walk.nextNode(); n; n = walk.nextNode()) { const at = n.data.indexOf(word)
      if (at < 0) continue
      text.focus()
      getSelection().setBaseAndExtent(n, at, n, at + word.length)
      return true }
    return false }"""


def write(person: Person, *paragraphs: str) -> None:
    page = person.page
    page.click(TEXT)
    for number, paragraph in enumerate(paragraphs):
        if number:
            page.keyboard.press("Enter")
        page.keyboard.type(paragraph)
    page.wait_for_selector(f"{TEXT} [data-overlay]", state="detached")
    page.wait_for_timeout(300)


def select_words(person: Person, words: str) -> None:
    assert person.page.evaluate(SELECT_WORD, words), f"{words!r} is not in the text"
    eventually(lambda: _assert(person.page.evaluate("getSelection().toString()") == words, "not selected"))


def pin_to(person: Person, note: str, words: str) -> None:
    open_scrapbook(person)
    if person.page.locator("[data-testid=scrapbook-card]").count() == 0:
        row(person, note).click()
    select_words(person, words)
    person.page.keyboard.press("Alt+p")
    eventually(lambda: _assert(row(person, note).locator(".places").count() == 1, "the note has no place"))


@given(parsers.parse('a new composes document in which I am Ann, an owner, with the text "{text}"'))
def _with_text(world: World, text: str):
    world.join("Ann", "composes").create()
    write(world.ann, text)


@given("a new composes document in which I am Ann, an owner, with three pages of text")
def _three_pages(world: World):
    world.join("Ann", "composes").create()
    filler = "The pilot schools kept their meters running through the winter, and the readings came in every hour. "
    write(world.ann, *[filler * 2] * 24, "Here is the zebra we want to find again.")


@given("the note is selected in the scrapbook")
def _note_selected(world: World):
    row(world.ann, "Is 11 % weather-corrected?").click()
    world.ann.page.locator("[data-testid=scrapbook-card]").wait_for()


@given(parsers.parse('my note "{note}" is pinned to a word on the third page'))
def _pinned_far(world: World, note: str):
    jot(world.ann, note)
    pin_to(world.ann, note, "zebra")
    world.ann.page.locator("[data-testid=text-scroller]").evaluate("e => e.scrollTo(0, 0)")


@given(parsers.parse('my note "{note}" is pinned to "{words}"'))
def _pinned(world: World, note: str, words: str):
    jot(world.ann, note)
    pin_to(world.ann, note, words)


@when(parsers.parse('I select "{words}" in the text and press Alt+P'))
def _select_and_pin(world: World, words: str):
    select_words(world.ann, words)
    world.ann.page.keyboard.press("Alt+p")


@then("the note's row shows that it has one place")
def _one_place(world: World):
    places = row(world.ann, "Is 11 % weather-corrected?").locator(".places")
    eventually(lambda: _assert(places.count() == 1 and places.inner_text().strip() == "1", "no place on the row"))


@then("a pin flag shows in the margin beside that paragraph")
def _flag(world: World):
    page = world.ann.page
    flag = page.locator("[data-testid=scrapbook-flag]")
    eventually(lambda: _assert(flag.count() == 1, f"{flag.count()} flags"))
    paragraph = page.locator(f'{TEXT} [data-paragraph="{flag.first.get_attribute("data-paragraph")}"]')
    assert "fell by 11 %" in paragraph.inner_text()
    text_box, flag_box = box(world.ann, TEXT), box(world.ann, "[data-testid=scrapbook-flag]")
    assert flag_box["x"] >= text_box["x"] + text_box["width"], (flag_box, text_box)


@when("I open the note and press Go beside its place")
def _go(world: World):
    page = world.ann.page
    if page.locator("[data-testid=scrapbook-card]").count() == 0:
        row(world.ann, "Check this").click()
    page.locator("[data-testid=scrapbook-card]").get_by_role("button", name="Go").click()


@then("the third page is in view with that word selected")
def _in_view(world: World):
    page = world.ann.page
    eventually(
        lambda: _assert(
            page.evaluate("getSelection().toString()") == "zebra", page.evaluate("getSelection().toString()")
        )
    )
    word = page.locator(f'{TEXT} [data-paragraph]:has-text("zebra")')
    scroller = box(world.ann, "[data-testid=text-scroller]")
    eventually(
        lambda: _assert(
            scroller["y"]
            <= box(world.ann, f'{TEXT} [data-paragraph]:has-text("zebra")')["y"]
            <= scroller["y"] + scroller["height"],
            "not in view",
        )
    )
    assert word.count() == 1


@when("I delete the sentence")
def _delete(world: World):
    page = world.ann.page
    select_words(world.ann, "Heating demand fell by 11 % in the first winter.")
    page.keyboard.press("Delete")
    eventually(lambda: _assert("fell by 11 %" not in page.locator(TEXT).inner_text(), "the sentence is still there"))


@when("I open the note")
def _open_note(world: World):
    page = world.ann.page
    if page.locator("[data-testid=scrapbook-card]").count() == 0:
        row(world.ann, "Is 11 % weather-corrected?").click()
    page.locator("[data-testid=scrapbook-card]").wait_for()


@then("its place says it is lost")
def _lost(world: World):
    place = world.ann.page.locator("[data-testid=scrapbook-card] .place.lost")
    eventually(
        lambda: _assert(place.count() == 1 and "place lost" in place.inner_text(), "the place is not shown as lost")
    )


@then("the note is still there")
def _still_there(world: World):
    assert "Is 11 % weather-corrected?" in rows(world.ann)


#: The words of each paragraph, without what the page draws in it that is not the text (another person's caret and its
#: name): the editor reads its text the same way, leaving out what is marked ``data-skip``.
WORDS = """() => [...document.querySelectorAll('[data-testid=text] [data-paragraph]')].map((p) => {
    const copy = p.cloneNode(true)
    copy.querySelectorAll('[data-skip]').forEach((e) => e.remove())
    return copy.textContent.trim() })"""


def words_of(person: Person) -> list[str]:
    return person.page.evaluate(WORDS)


# -- sharing a copy --------------------------------------------------------------------------------------------------
ENTRIES = "ol.log > li.entry"


def history_authors(person: Person) -> list[str]:
    return [w.strip() for w in person.page.locator(f"{ENTRIES} .who").all_inner_texts()]


@given("my cursor is at the end of the first paragraph")
def _cursor_at_end(world: World):
    write(world.ann, "The pilot winter was mild. ")
    world.ann.page.click(TEXT)
    world.ann.page.keyboard.press("Control+End")


@when("I open the note and choose Share into document")
def _share(world: World):
    page = world.ann.page
    world.entries_before = len(history_authors(world.ann))
    if page.locator("[data-testid=scrapbook-card]").count() == 0:
        row(world.ann, "Degree days were below average.").click()
    page.locator("[data-testid=scrapbook-card]").get_by_role("button", name="Share into document").click()


@then(parsers.parse('"{text}" is in the text where my cursor was'))
def _in_text(world: World, text: str):
    want = f"The pilot winter was mild. {text}"
    eventually(lambda: _assert(world.ann.paragraphs()[:1] == [want], world.ann.paragraphs()))


@then("the history shows it as my edit")
def _my_edit(world: World):
    def check():
        authors = history_authors(world.ann)
        assert len(authors) > world.entries_before, authors
        assert authors[-1] == "ann", authors

    eventually(check)


@then("my note says when I shared it")
def _says_shared(world: World):
    meta = world.ann.page.locator("[data-testid=scrapbook-card] .meta")
    eventually(lambda: _assert("shared on" in meta.inner_text(), meta.inner_text()))


@then("Ben sees the new text, but nothing about my note")
def _ben_sees(world: World):
    ben = world.people["Ben"]
    ben.open()
    ben.wait_until_open()
    want = "The pilot winter was mild. Degree days were below average."
    eventually(lambda: _assert(words_of(ben)[:1] == [want], words_of(ben)))
    assert ben.page.locator("[data-testid=scrapbook-flag]").count() == 0
    open_scrapbook(ben)
    eventually(lambda: _assert(rows(ben) == [], rows(ben)))


# -- dragging a note, and a flag that opens the scrapbook ------------------------------------------------------------
@given(parsers.parse('I have a folder "{name}"'))
def _have_folder(world: World, name: str):
    open_scrapbook(world.ann)
    _make_folder(world, name)


@when(parsers.parse('I drag "{text}" onto the folder "{folder}"'))
def _drag_into(world: World, text: str, folder: str):
    page = world.ann.page
    target = page.locator(f'{PANEL} section[data-folder="{folder}"] .folder-head')
    row(world.ann, text).drag_to(target)


@given("I have closed the scrapbook")
def _closed_it(world: World):
    page = world.ann.page
    page.locator(f'{PANEL} button[aria-label="Close"]').click()
    page.locator(PANEL).wait_for(state="detached")


@when("I click the flag beside that paragraph")
def _click_flag(world: World):
    world.ann.page.locator("[data-testid=scrapbook-flag]").first.click()


@then(parsers.parse('the scrapbook shows only "{text}", with its card open'))
def _only_pinned(world: World, text: str):
    page = world.ann.page
    page.locator(PANEL).wait_for()
    shown = lambda: [t.strip() for t in page.locator(f"{PANEL} {ROW} .title").all_inner_texts()]  # noqa: E731
    eventually(lambda: _assert(shown() == [text], shown()))
    page.locator("[data-testid=scrapbook-pinned] [data-testid=scrapbook-card]").wait_for()


@when("I choose Show all")
def _show_all(world: World):
    world.ann.page.locator("[data-testid=scrapbook-pinned]").get_by_role("button", name="Show all").click()
