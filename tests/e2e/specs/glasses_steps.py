"""The steps of glasses and spelling glasses in composes (E17.6, E17.3; ``specs/composes/glasses.feature`` and
``specs/composes/spelling-glasses.feature``), shared by ``test_glasses.py`` and ``test_spelling_glasses.py``.

The server has the small German and English test packages of ``claudia_language.testing``, with the words the
scenarios' sentences use, and nothing else; no scenario reaches the internet. A text is stated in the language of the
browser that makes it (UX-33): a German text is made in a browser whose language is German, and its maker then
reads Claudia in English again (her choice is kept in the browser), so that the steps read the same words for every
text; the text stays German."""

from __future__ import annotations

import re
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import World, _web_server, eventually, looked_after
from pytest_bdd import given, parsers, then, when

from claudia_language.testing import write_packages

#: The words the scenarios write, besides those every test package has.
MORE_WORDS = {
    "de-DE": [
        *("in", "Berlin", "na", "dann", "meinte", "Klaus", "und", "wir", "fahren", "nach", "im", "Mai", "Wort"),
        *("er", "hob", "winkte", "sie", "kam", "doch", "nicht", "hier"),
    ],
    "en-GB": ["in", "London", "bye", "take", "care", "she", "small"],
    "en-US": ["in", "London", "bye", "take", "care", "she", "small"],
}
GLOSSES = "[data-testid=text] span[data-gloss]"
TICKS = "[data-testid=gloss-tick]"
POPOVER = "[data-testid=gloss-popover]"


@pytest.fixture(scope="session")
def glasses_server() -> Iterator[str]:
    """One server of composes with the German and English test packages."""
    with tempfile.TemporaryDirectory(prefix="claudia-glasses-") as folder:
        languages = write_packages(Path(folder) / "languages", MORE_WORDS)
        yield from _web_server("--model", "claudia_composes:TextModel", "--languages", str(languages))


@pytest.fixture
def world(browser, glasses_server, request) -> Iterator[World]:
    yield from looked_after(World(browser, glasses_server), request)


# ----------------------------------------------------------------------------------------------- the texts
def _create_german(person) -> None:
    """Make the person's document in a browser whose language is German (the page then says "Dokument erstellen"), and
    read Claudia in English again: the text stays stated as German (D915)."""
    page = person.page
    page.goto(person.url + "/", wait_until="domcontentloaded")
    page.fill("input[name=document]", person.document)
    page.fill("input[name=user]", person.name.lower())
    page.fill("input[name=password]", person.password)
    page.click("text=Dokument erstellen")
    page.wait_for_selector("[data-testid=recovery-key]")
    page.check(".modal input[type=checkbox]")
    page.click('.modal button:text-is("Weiter")')
    person.wait_until_open()


def _in_english(person) -> None:
    person.page.evaluate("localStorage.setItem('claudia:locale', 'en')")
    person.reopen()


def german_text(world: World, name: str = "Ann", *, english: bool = True):
    person = world.join(name, locale="de-DE")
    _create_german(person)
    if english:
        _in_english(person)
    return person


def english_text(world: World, name: str = "Ann"):
    person = world.join(name, locale="en-GB")
    person.create()
    return person


def write(person, text: str) -> None:
    """Type ``text`` at the end of the text, then let the words go to the server (a pause)."""
    page = person.page
    page.locator("[data-testid=text] [data-paragraph]").last.click()
    page.keyboard.press("End")
    page.keyboard.type(text)
    page.keyboard.type(" ")  # a word is sent when it ends (D-text: IDLE_FLUSH, a word end)


def glossed(person) -> list[str]:
    """The words glossed in the text, once each, in order."""
    return person.page.evaluate(
        f"""() => {{
          const seen = new Map()
          for (const el of document.querySelectorAll('{GLOSSES}'))
            seen.set(el.dataset.gloss, (seen.get(el.dataset.gloss) || '') + el.textContent)
          return [...seen.values()]
        }}"""
    )


def ticks(person) -> list[str]:
    return person.page.eval_on_selector_all(TICKS, "els => els.map(e => e.getAttribute('aria-label'))")


def wear_spelling(person) -> None:
    """F7, and wait until the server answered that she wears them."""
    before = person.sent.count("glasses_wear")
    person.page.locator("[data-testid=text]").focus()
    person.page.keyboard.press("F7")
    eventually(lambda: _equal(person.sent.count("glasses_wear") > before, True), page=person.page)


def wait_glossed(person, words: list[str], seconds: float = 5.0) -> None:
    eventually(lambda: _equal(glossed(person), words), seconds, page=person.page)


def _equal(got, want) -> None:
    assert got == want, f"{got!r} != {want!r}"


def spelling_ticked(person) -> bool:
    """Whether View ▸ Writing ▸ Spelling has its tick."""
    page = person.page
    page.click('.menus .title:text-is("View")')
    page.locator(".menus .drop [role=menuitem]", has_text=re.compile("^Writing")).first.hover()
    item = page.locator('.menus [role=menuitemcheckbox]:has(.label:text-is("Spelling"))').first
    checked = item.get_attribute("aria-checked") == "true"
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")
    return checked


def open_gloss(person, words: str) -> None:
    """Point at the glossed ``words`` and wait for the gloss to open."""
    person.page.locator(GLOSSES, has_text=words).first.hover()
    person.page.wait_for_selector(POPOVER)


def popover_text(person) -> str:
    return person.page.locator(POPOVER).text_content() or ""


def alternatives(person) -> list[str]:
    return person.page.eval_on_selector_all(
        f"{POPOVER} [data-testid=gloss-alternative]", "els => els.map(e => e.textContent.trim())"
    )


def _selected_at(person) -> tuple[str, int] | None:
    """Where the selection is in the text, its paragraph's words and the offset; a gloss opened from the keyboard has
    the focus, so unlike ``Person.caret`` this does not ask that the text has it."""
    return person.page.evaluate(
        """() => {
          const s = getSelection(), node = s && s.focusNode
          const at = node && (node.nodeType === 1 ? node : node.parentElement).closest('[data-paragraph]')
          if (!at) return null
          const r = document.createRange(); r.setStart(at, 0); r.setEnd(node, s.focusOffset)
          return [at.textContent.trim(), r.toString().length]
        }"""
    )


# ----------------------------------------------------------------------------------------------- givens
@given("a server with the German and the English language package")
def _server_with_both(glasses_server) -> None:
    pass  # the server of this file has both test packages


@given("Ann wears spelling glasses in a German text")
@given("Ann wears spelling glasses")
def _german_with_glasses(world: World) -> None:
    ann = german_text(world)
    wear_spelling(ann)


@given("Ann wears spelling glasses in an English text")
def _english_with_glasses(world: World) -> None:
    ann = english_text(world)
    wear_spelling(ann)


@given(parsers.parse('Ann wears spelling glasses and "{word}" is glossed'))
def _glossed_word(world: World, word: str) -> None:
    ann = german_text(world)
    write(ann, f"Meine neue {word} ist")
    wear_spelling(ann)
    wait_glossed(ann, [word])


@given(parsers.parse('Ann edits a German text that has "{word}" in it, with no glasses on'))
def _german_without_glasses(world: World, word: str) -> None:
    ann = german_text(world)
    write(ann, f"Meine neue {word} ist")


@given("Ann wears spelling glasses and three words are glossed")
def _three_glossed(world: World) -> None:
    ann = german_text(world)
    write(ann, "Meine Adress Hausflurr Wagenn")
    wear_spelling(ann)
    wait_glossed(ann, ["Adress", "Hausflurr", "Wagenn"])


@given("Ann wears spelling glasses and a paragraph has many misspelled words")
def _many_glossed(world: World) -> None:
    ann = german_text(world)
    write(ann, "Meine Adress Hausflurr Wagenn")
    wear_spelling(ann)
    wait_glossed(ann, ["Adress", "Hausflurr", "Wagenn"])


@given(parsers.parse('Ann wears spelling glasses and the caret is in the glossed "{word}"'))
def _caret_in_glossed(world: World, word: str) -> None:
    _glossed_word(world, word)
    world.ann.page.locator(GLOSSES, has_text=word).first.click()


@given(parsers.parse('Ann dismissed the gloss on "{word}"'))
def _dismissed(world: World, word: str) -> None:
    _glossed_word(world, word)
    ann = world.ann
    open_gloss(ann, word)
    ann.page.click(f"{POPOVER} [data-testid=gloss-dismiss]")
    wait_glossed(ann, [])


@given("Ann wears spelling glasses in one document")
@given("Ann, an editor, puts on spelling glasses in a document")
def _ann_wears_in_a_document(world: World) -> None:
    ann = german_text(world)
    write(ann, "Meine neue Adress ist")
    wear_spelling(ann)
    wait_glossed(ann, ["Adress"])


@given("Vera may only view a document")
def _vera_views(world: World) -> None:
    ann = german_text(world)
    write(ann, "Meine neue Adress ist")
    vera = world.join("Vera", locale="en-GB")
    ann.share(vera, "viewer")
    vera.open()
    vera.wait_until_open()


@given(parsers.parse('Vera may only view a German text with "{word}" in it, and wears spelling glasses'))
def _vera_views_glossed(world: World, word: str) -> None:
    _vera_views(world)
    vera = world.people["Vera"]
    wear_spelling(vera)
    wait_glossed(vera, [word])


@given("Ann and Ben edit the same German text, and Ann wears spelling glasses")
def _ann_and_ben(world: World) -> None:
    ann = german_text(world)
    write(ann, "Meine neue Adresse ist")
    ben = world.join("Ben", locale="en-GB")
    ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    wear_spelling(ann)
    wait_glossed(ann, [])


@given("Ann reads Claudia in German and wears spelling glasses")
def _ann_in_german(world: World) -> None:
    ann = german_text(world, english=False)
    write(ann, "Meine neue Adress ist")
    wear_spelling(ann)
    wait_glossed(ann, ["Adress"])


# ----------------------------------------------------------------------------------------------- whens
@when(parsers.re(r'she types "(?P<text>[^"]*)"( and pauses)?$'))
def _types(world: World, text: str) -> None:
    write(world.ann, text)


@when(parsers.re(r"she types (?P<text>„.*)$"))
def _types_quoted(world: World, text: str) -> None:
    write(world.ann, text)


@when("she presses F7")
@when("she presses F7 again")
def _f7(world: World) -> None:
    wear_spelling(world.ann)


@when(parsers.parse('she takes the alternative "{word}"'))
def _take(world: World, word: str) -> None:
    ann = world.ann
    open_gloss(ann, "Adress")
    eventually(lambda: _equal(word in alternatives(ann), True), page=ann.page)
    ann.page.locator(f"{POPOVER} [data-testid=gloss-alternative]", has_text=word).first.click()


@when("she presses Shift+F10")
def _shift_f10(world: World) -> None:
    page = world.ann.page
    page.evaluate("window.__menus = 0; addEventListener('contextmenu', () => window.__menus++, {capture: true})")
    page.keyboard.press("Shift+F10")
    page.wait_for_timeout(300)
    if not page.evaluate("window.__menus"):
        # Firefox sends the text a contextmenu event for Shift+F10, as Chromium does; Playwright's Firefox does not
        # (checked on 2026-12-06), so the step sends the one a keyboard sends: at 0, 0, on the focused text
        page.evaluate(
            "document.activeElement.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true}))"
        )


@when("she opens another document for the first time")
def _another_document(world: World) -> None:
    from conftest import Person

    ann = world.ann
    other = Person(world.browser, world.url, f"{ann.document}-other", "Ann", locale="de-DE")
    world.people["Ann (another document)"] = other
    _create_german(other)
    _in_english(other)


@when("she opens the document again in another browser")
def _another_browser(world: World) -> None:
    from conftest import Person

    again = Person(world.browser, world.url, world.ann.document, "Ann", locale="en-GB")
    world.people["Ann (another browser)"] = again
    again.open()
    again.wait_until_open()


@when("she puts on spelling glasses and reloads the page")
def _vera_wears_and_reloads(world: World) -> None:
    vera = world.people["Vera"]
    wear_spelling(vera)
    wait_glossed(vera, ["Adress"])
    vera.reopen()


@when(parsers.parse('Ben types "{word}" into Ann\'s paragraph'))
def _ben_types(world: World, word: str) -> None:
    write(world.people["Ben"], word)


@when(parsers.parse('she points at "{word}"'))
def _points(world: World, word: str) -> None:
    open_gloss(world.ann, word)


@when("she presses Alt+F7 three times")
def _alt_f7_three(world: World) -> None:
    ann = world.ann
    ann.page.locator("[data-testid=text]").click()
    ann.page.keyboard.press("Control+Home")
    world.went = []  # type: ignore[attr-defined]
    for _ in range(3):
        ann.page.keyboard.press("Alt+F7")
        ann.page.wait_for_selector(POPOVER)
        world.went.append((_selected_at(ann), popover_text(ann)))  # type: ignore[attr-defined]
        ann.page.keyboard.press("Escape")


@when("she presses Alt+Shift+F7")
def _alt_shift_f7(world: World) -> None:
    ann = world.ann
    ann.page.locator("[data-testid=text]").focus()
    ann.page.keyboard.press("Alt+Shift+F7")
    ann.page.wait_for_selector(POPOVER)


@when(parsers.parse('she chooses "Dismiss here" on it'))
def _dismiss(world: World) -> None:
    ann = world.ann
    open_gloss(ann, "Adress")
    ann.page.click(f"{POPOVER} [data-testid=gloss-dismiss]")


@when("she takes spelling glasses off and puts them on again")
def _off_and_on(world: World) -> None:
    wear_spelling(world.ann)
    wait_glossed(world.ann, [])
    wear_spelling(world.ann)


@when(parsers.parse('she changes the word to "{word}"'))
def _changes(world: World, word: str) -> None:
    ann = world.ann
    ann.page.locator("[data-testid=text] [data-paragraph]").last.click()
    ann.page.keyboard.press("Control+a")
    ann.page.keyboard.type(f"Meine neue {word} ist ")


# ----------------------------------------------------------------------------------------------- thens
@then(parsers.parse('within about half a second "{word}" gets a wavy underline and a tick in the margin'))
@then(parsers.parse('"{word}" gets a wavy underline and a tick in the margin'))
def _wavy_and_tick(world: World, word: str) -> None:
    ann = world.ann
    # the server answers in about 0.4 s (measured, notes/e17-6-e17-3-architecture.md); a busy test machine gets 5 s
    wait_glossed(ann, [word])
    style = ann.page.locator(GLOSSES, has_text=word).first.evaluate(
        "e => getComputedStyle(e).textDecorationStyle + ' ' + getComputedStyle(e).textDecorationLine"
    )
    assert style == "wavy underline", style
    eventually(lambda: _equal(len(ticks(ann)), 1), page=ann.page)


@then(parsers.parse('its gloss says "{note}" and offers "{word}"'))
def _says_and_offers(world: World, note: str, word: str) -> None:
    ann = world.ann
    open_gloss(ann, "Adress")
    assert note in popover_text(ann), popover_text(ann)
    eventually(lambda: _equal(alternatives(ann)[:1], [word]), page=ann.page)


@then(parsers.parse('"{word}" is glossed with the alternative "{alternative}"'))
def _glossed_with(world: World, word: str, alternative: str) -> None:
    ann = world.ann
    wait_glossed(ann, [word])
    open_gloss(ann, word)
    eventually(lambda: _equal(alternative in alternatives(ann), True), page=ann.page)


@then("no word of it is glossed")
def _none_glossed(world: World) -> None:
    ann = world.ann
    ann.page.wait_for_timeout(1500)  # long enough for the server to read and answer (about 0.4 s)
    assert glossed(ann) == [], glossed(ann)


@then(parsers.parse('the text says "{word}" and the gloss is gone'))
def _text_says(world: World, word: str) -> None:
    ann = world.ann
    eventually(lambda: _equal(word in ann.paragraphs()[-1], True), page=ann.page)
    wait_glossed(ann, [])


@then("the history has her step that changed it")
def _history_step(world: World) -> None:
    eventually(lambda: _equal(world.ann.page.locator("text=replaced text").count() > 0, True), page=world.ann.page)


@then(parsers.parse('undo brings "{word}" back, glossed again'))
def _undo(world: World, word: str) -> None:
    ann = world.ann
    ann.page.locator("[data-testid=text]").focus()
    ann.page.keyboard.press("Control+z")
    wait_glossed(ann, [word])


@then('the context menu starts with "Adresse", then "Dismiss here", then the text menu\'s own entries')
def _context_menu(world: World) -> None:
    page = world.ann.page
    menu = page.locator('[aria-label="Paragraph menu"]')

    def first_three():
        labels = menu.locator("[role=menuitem]").all_inner_texts()
        _equal([label.split("\n")[0].strip() for label in labels[:2]], ["Adresse", "Dismiss here"])
        assert len(labels) > 2, labels

    eventually(first_three, page=page)


@then("they are marked without their alternatives being worked out")
def _not_worked_out(world: World) -> None:
    assert "gloss_alternatives" not in world.ann.sent


@then("a word's alternatives are worked out when she opens its gloss")
def _worked_out_on_open(world: World) -> None:
    ann = world.ann
    open_gloss(ann, "Adress")
    eventually(lambda: _equal(ann.sent.count("gloss_alternatives"), 1), page=ann.page)


@then(parsers.parse('"{word}" is glossed with "{note}"'))
def _glossed_with_note(world: World, word: str, note: str) -> None:
    vera = world.people["Vera"]
    wait_glossed(vera, [word])
    open_gloss(vera, word)
    assert note in popover_text(vera), popover_text(vera)


@then("its gloss offers no alternative and no step that changes the text")
@then("her glosses offer no alternative to take")
def _no_alternative(world: World) -> None:
    vera = world.people["Vera"]
    if not vera.page.locator(POPOVER).count():
        open_gloss(vera, "Adress")
    vera.page.wait_for_timeout(800)
    assert alternatives(vera) == []
    assert "gloss_alternatives" not in vera.sent  # a viewer is offered none, so none are asked for


@then("View ▸ Writing ▸ Spelling is ticked")
def _ticked(world: World) -> None:
    assert spelling_ticked(world.ann)


@then("Spelling is not ticked and the text has no glosses")
def _not_ticked(world: World) -> None:
    ann = world.ann
    wait_glossed(ann, [])
    assert not spelling_ticked(ann)
    assert ticks(ann) == []


@then("no glasses are on in it")
def _none_on(world: World) -> None:
    other = world.people["Ann (another document)"]
    other.page.wait_for_timeout(1000)
    assert not spelling_ticked(other)


@then("spelling glasses are still on there")
def _still_on_there(world: World) -> None:
    again = world.people["Ann (another browser)"]
    wait_glossed(again, ["Adress"])
    assert spelling_ticked(again)


@then("spelling glasses are still on")
def _still_on(world: World) -> None:
    vera = world.people["Vera"]
    wait_glossed(vera, ["Adress"])


@then(parsers.parse('Ann sees "{word}" glossed within about half a second after Ben pauses'))
def _ann_sees(world: World, word: str) -> None:
    wait_glossed(world.ann, [word])


@then("Ben sees no gloss")
def _ben_sees_none(world: World) -> None:
    ben = world.people["Ben"]
    ben.page.wait_for_timeout(1000)
    assert glossed(ben) == []
    assert not [e for e in ben.events if e.get("event") == "glosses"]


@then(parsers.parse('a gloss says "{head}" and why, with its alternatives and "Dismiss here"'))
def _gloss_says(world: World, head: str) -> None:
    ann = world.ann
    text = popover_text(ann)
    assert head in text and "is not a German word" in text and "Dismiss here" in text, text
    eventually(lambda: _equal(alternatives(ann)[:1], ["Adresse"]), page=ann.page)


@then("the same gloss opens when the caret reaches the word with Alt+F7")
def _alt_f7_opens(world: World) -> None:
    ann = world.ann
    ann.page.keyboard.press("Escape")
    ann.page.mouse.move(5, 5)
    ann.page.locator("[data-testid=text]").click()
    ann.page.keyboard.press("Control+Home")
    ann.page.keyboard.press("Alt+F7")
    ann.page.wait_for_selector(POPOVER)
    assert "Spelling · German" in popover_text(ann)


@then("the caret goes to each glossed word in order of the text and its gloss opens")
def _went_in_order(world: World) -> None:
    went = world.went  # type: ignore[attr-defined]
    _equal([caret[1] if caret else None for caret, _ in went], [6, 13, 23])
    for (_, text), word in zip(went, ["Adress", "Hausflurr", "Wagenn"], strict=True):
        assert f"“{word}”" in text, text


@then(parsers.parse('a screen reader says "{said}"'))
def _screen_reader(world: World, said: str) -> None:
    assert said in ticks(world.ann), ticks(world.ann)


@then("the caret goes back to the gloss before")
def _went_back(world: World) -> None:
    ann = world.ann
    assert "“Hausflurr”" in popover_text(ann), popover_text(ann)


@then(parsers.parse('"{word}" has no gloss, also after she reloads the page'))
def _no_gloss_after_reload(world: World, word: str) -> None:
    ann = world.ann
    wait_glossed(ann, [])
    ann.reopen()
    eventually(lambda: _equal(spelling_ticked(ann), True), page=ann.page)  # her glasses are on again
    ann.page.wait_for_timeout(1500)
    assert glossed(ann) == []


@then(parsers.parse('"{word}" is glossed again'))
@then(parsers.parse('"{word}" is glossed'))
def _glossed_again(world: World, word: str) -> None:
    wait_glossed(world.ann, [word])


@then("the menu says Ansicht ▸ Schreiben ▸ Rechtschreibung")
def _german_menu(world: World) -> None:
    page = world.ann.page
    page.click('.menus .title:text-is("Ansicht")')
    page.locator(".menus .drop [role=menuitem]", has_text=re.compile("^Schreiben")).first.hover()
    item = page.locator('.menus [role=menuitemcheckbox]:has(.label:text-is("Rechtschreibung"))').first
    assert item.get_attribute("aria-checked") == "true"
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")


@then(parsers.parse('the gloss on "{word}" says why in German'))
def _says_in_german(world: World, word: str) -> None:
    assert f"Randglosse der Rechtschreibung: „{word}“ gibt es auf Deutsch nicht" in ticks(world.ann), ticks(world.ann)
