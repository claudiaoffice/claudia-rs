"""The outline panel of composes: the steps of ``claudiaoffice-log/specs/composes/outline.feature`` (E9.12, D1920 to
D1924).

The text of every scenario is typed into a new document: the title, then each heading followed by its paragraphs, which
say whose they are ("Sites paragraph 2"), so that a step can tell that every heading kept its own paragraphs after a
move. The headings get their styles from the style box, one at a time, each waited for. Sections are moved the way a
person moves them: a pointer dragged over the panel's rows, its keys, or the Heading menu.
"""

from __future__ import annotations

import re

from conftest import eventually
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("../../../claudiaoffice-log/specs/composes/outline.feature")

PARAGRAPHS = "[data-testid=text] [data-paragraph]"
PANEL = "[data-testid=outline-panel]"
ROWS = f"{PANEL} [data-heading]"
STYLE_IDS = {"Heading 1": "heading-1", "Heading 2": "heading-2", "Title": "title"}


def _quoted(text: str) -> list[str]:
    return re.findall(r'"([^"]*)"', text)


def _equal(got, want) -> None:
    assert got == want, f"{got!r} != {want!r}"


# ----------------------------------------------------------------------------- the text
def _text(page) -> list[tuple[str, str]]:
    """Each paragraph of the text as (its words, its style). What the editor marks ``data-skip`` is not words: a
    colleague's caret with its name, a marker."""
    return page.evaluate(
        f"""() => [...document.querySelectorAll('{PARAGRAPHS}')].map(e => {{
              const words = e.cloneNode(true)
              words.querySelectorAll('[data-skip]').forEach(n => n.remove())
              return [words.textContent.trim(), ([...e.classList].find(c => c.startsWith('st-')) || 'st-').slice(3)]
            }})"""
    )


def _headings(page) -> list[str]:
    return [words for words, style in _text(page) if style.startswith("heading-")]


def _owned(page) -> bool:
    """Does every body paragraph stand under the heading whose name it carries ("Sites paragraph 2" under Sites)?"""
    under = None
    for words, style in _text(page):
        if style.startswith("heading-"):
            under = words
        elif style == "body" and " paragraph " in words and not words.startswith(f"{under} paragraph "):
            return False
    return True


def _paragraph(page, words: str):
    """The paragraph whose words are ``words`` (a colleague's caret in it does not count, see ``_text``)."""
    eventually(lambda: _equal(words in [w for w, _ in _text(page)], True), page=page)
    return page.locator(PARAGRAPHS).nth([w for w, _ in _text(page)].index(words))


def _put_caret(page, words: str, *, at_start: bool = False) -> None:
    _paragraph(page, words).click()
    page.keyboard.press("Home" if at_start else "End")


def _style(page, words: str, style: str) -> None:
    """Give the paragraph ``words`` the style ``style`` from the style box, and wait until the text shows it."""
    _put_caret(page, words)
    page.click("[data-testid=style-button]")
    page.click(f'.style-opt[data-style="{style}"]')
    eventually(lambda: _equal(dict(_text(page)).get(words), style), page=page)


NEW_TEXT = 'a new composes text "{name}" in which I am Ann, an owner, with the title "{title}" and these sections:'


@given(parsers.parse(NEW_TEXT))
def _new_text(world, name, title, datatable):  # noqa: ARG001 - every scenario gets a document of its own
    world.join("Ann").create()
    page = world.ann.page
    sections = [(row[0], int(row[1]), int(row[2])) for row in datatable[1:]]
    lines = [title]
    for heading, _, paragraphs in sections:
        lines += [heading, *(f"{heading} paragraph {k}" for k in range(1, paragraphs + 1))]
    page.click("[data-testid=text]")
    for n, line in enumerate(lines):
        if n:
            page.keyboard.press("Enter")
        page.keyboard.type(line)
    eventually(lambda: _equal([words for words, _ in _text(page)], lines), page=page)
    _style(page, title, "title")
    for heading, level, _ in sections:
        _style(page, heading, f"heading-{level}")
    _put_caret(page, title, at_start=True)  # Ann's own zone in the title, away from where a colleague will write
    world.sections = [heading for heading, _, _ in sections]


@then(parsers.re(r"the text reads (?P<names>.+?)(?:, each heading with its own paragraphs| again)?$"))
def _text_reads(world, names):
    eventually(lambda: _equal(_headings(world.ann.page), _quoted(names)), page=world.ann.page)
    assert _owned(world.ann.page), _text(world.ann.page)


@then(parsers.re(r"Ben's text reads (?P<names>.+)$"))
def _ben_reads(world, names):
    page = world.people["Ben"].page
    eventually(lambda: _equal(_headings(page), _quoted(names)), page=page)
    assert _owned(page), _text(page)


@then('the text still shows "Sites" and "Interviews"')
def _text_still_shows(world):
    assert {"Sites", "Interviews"} <= set(_headings(world.ann.page))


@then("the text still shows every section")
def _every_section(world):
    _equal(_headings(world.ann.page), world.sections)


@when("I undo once")
def _undo(world):
    world.ann.page.keyboard.press("Escape")
    world.ann.menu("Edit", "Undo")


# ----------------------------------------------------------------------------- the panel
def _open_outline(person) -> None:
    """View ▸ Document Outline. Found by its name, not by the start of its words: a switch keeps room for its tick."""
    page = person.page
    page.click('.menus .title:text-is("View")')
    page.locator(".menus .drop [role^=menuitem]", has_text="Document Outline").first.click()
    page.wait_for_selector(PANEL)


def _row(page, words: str):
    return page.locator(f'{ROWS}:has(.words:text-is("{words}"))')


def _rows(page) -> list[tuple[str, int]]:
    """The rows shown, as (words, level in the tree)."""
    return page.evaluate(
        f"""() => [...document.querySelectorAll('{ROWS}')].map(e =>
              [e.querySelector('.words').textContent.trim(), Number(e.getAttribute('aria-level'))])"""
    )


@when("I choose View ▸ Document Outline")
def _choose_outline(world):
    _open_outline(world.ann)


@given("the outline panel is open")
def _outline_open(world):
    _open_outline(world.ann)


@given(parsers.parse('the outline panel is open and "{words}" is chosen in it'))
def _outline_open_with(world, words):
    _open_outline(world.ann)
    _row(world.ann.page, words).focus()


@then(parsers.re(r"the outline panel shows (?P<names>.+) in this order$"))
def _panel_shows(world, names):
    eventually(lambda: _equal([w for w, _ in _rows(world.ann.page)], _quoted(names)), page=world.ann.page)


@then('"Sites" and "Interviews" are indented under "Methods"')
def _indented(world):
    rows = dict(_rows(world.ann.page))
    _equal((rows["Methods"], rows["Sites"], rows["Interviews"]), (1, 2, 2))


@then('the outline does not show "Field study"')
def _no_title(world):
    assert "Field study" not in dict(_rows(world.ann.page))


@then("the outline shows the same order")
def _same_order(world):
    page = world.ann.page
    eventually(lambda: _equal([w for w, _ in _rows(page)], _headings(page)), page=page)


@when(parsers.parse('I choose "{words}" in the outline'))
def _choose_row(world, words):
    _row(world.ann.page, words).click()


SHOWN_AND_CHOSEN = 'the text shows "{words}" with the caret at its start, and "{same}" is still chosen in the outline'


@then(parsers.parse(SHOWN_AND_CHOSEN))
def _shown_and_chosen(world, words, same):
    page = world.ann.page
    eventually(lambda: _equal(_row(page, words).get_attribute("aria-current"), "location"), page=page)
    assert _paragraph(page, words).is_visible()
    _still_chosen(world, same)


@when("I press Enter")
def _enter(world):
    world.ann.page.keyboard.press("Enter")


@when("I press Alt+Shift+Right")
def _alt_shift_right(world):
    world.ann.page.keyboard.press("Alt+Shift+ArrowRight")


@then(parsers.parse('"{words}" is a heading of level 2 with the style Heading 2'))
def _level_two(world, words):
    eventually(lambda: _equal(dict(_text(world.ann.page)).get(words), "heading-2"), page=world.ann.page)


@then(parsers.parse('I am typing at the start of "{words}"'))
def _typing_at(world, words):
    eventually(lambda: _equal(world.ann.caret(), (words, 0)), page=world.ann.page)


def _drag(page, words: str, to_y: float) -> None:
    """Press on the row ``words`` and drag the pointer to ``to_y``, in steps, as a hand does; then let go."""
    box = _row(page, words).bounding_box()
    assert box, words
    x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x, y + (6 if to_y > y else -6), steps=2)
    page.mouse.move(x, to_y, steps=8)
    page.mouse.up()


def _top(page, words: str) -> float:
    box = _row(page, words).bounding_box()
    assert box, words
    return box["y"] + 2


def _below(page, words: str) -> float:
    """Just under the section of the row ``words``: above the next row of its level or a higher one, or under the
    last row."""
    rows = _rows(page)
    at = [w for w, _ in rows].index(words)
    level = rows[at][1]
    after = next((w for w, lvl in rows[at + 1 :] if lvl <= level), None)
    if after is not None:
        return _top(page, after)
    box = page.locator(ROWS).last.bounding_box()
    assert box
    return box["y"] + box["height"] - 2


@when(parsers.parse('I drag "{words}" in the outline below "{other}"'))
def _drag_below(world, words, other):
    _drag(world.ann.page, words, _below(world.ann.page, other))


@when(parsers.parse('I drag "{words}" in the outline above "{other}"'))
def _drag_above(world, words, other):
    _drag(world.ann.page, words, _top(world.ann.page, other))


@when(parsers.parse('I drag "{words}" in the outline between "{first}" and "{second}"'))
def _drag_between(world, words, first, second):  # noqa: ARG001 - between them is just above the second
    _drag(world.ann.page, words, _top(world.ann.page, second))


@then("the drop is not offered there")
def _not_there(world):
    headings = _headings(world.ann.page)
    _equal(headings[headings.index("Sites") + 1], "Interviews")


@then(parsers.parse('"{words}" stays a heading of level 1'))
def _stays_level_one(world, words):
    eventually(lambda: _equal(dict(_text(world.ann.page)).get(words), "heading-1"), page=world.ann.page)


@when(parsers.parse('I fold "{words}" in the outline'))
def _fold(world, words):
    _row(world.ann.page, words).locator("button.fold").click()


@then('the outline hides "Sites" and "Interviews" and says that "Methods" has 2 headings inside')
def _folded(world):
    page = world.ann.page
    shown = [w for w, _ in _rows(page)]
    assert "Sites" not in shown and "Interviews" not in shown, shown
    _equal(_row(page, "Methods").locator(".inside").inner_text(), "2 inside")


@when("I press Alt+Shift+Down")
def _alt_shift_down(world):
    world.ann.page.keyboard.press("Alt+Shift+ArrowDown")


@when("I press Alt+Shift+Left")
def _alt_shift_left(world):
    world.ann.page.keyboard.press("Alt+Shift+ArrowLeft")


@then(parsers.parse('"{words}" is still chosen in the outline'))
def _still_chosen(world, words):
    page = world.ann.page
    # the row's words, or the start of whatever has the keyboard instead, so that a failure says where it went
    focused = (
        "document.activeElement?.querySelector('.words')?.textContent.trim()"
        " ?? document.activeElement?.outerHTML.slice(0, 120)"
    )
    eventually(lambda: _equal(page.evaluate(focused), words), page=page)


@when(parsers.parse('I put the caret in the second paragraph under "{words}"'))
def _caret_under(world, words):
    _put_caret(world.ann.page, f"{words} paragraph 2")


@then(parsers.parse('the outline marks "{words}"'))
def _marks(world, words):
    row = _row(world.ann.page, words)
    eventually(lambda: _equal(row.get_attribute("aria-current"), "location"), page=world.ann.page)


@when(parsers.parse('I type "{words}" in the outline\'s filter'))
def _filter(world, words):
    world.ann.page.fill("[data-testid=outline-filter]", words)


@then('the outline shows "Interviews" under "Methods" and no other heading under it')
def _filtered(world):
    eventually(lambda: _equal(_rows(world.ann.page), [["Methods", 1], ["Interviews", 2]]), page=world.ann.page)


@when("I move the outline panel by its title bar to the lower left")
def _move_panel(world):
    page = world.ann.page
    header = page.locator(f"{PANEL} header h2")
    box = header.bounding_box()
    assert box
    height = page.viewport_size["height"]
    page.mouse.move(box["x"] + 10, box["y"] + box["height"] / 2)
    page.mouse.down()
    page.mouse.move(box["x"] + 10, height - 160, steps=10)
    page.mouse.up()


@when("I reload the page and open the outline again")
def _reload(world):
    world.ann.reopen()
    _open_outline(world.ann)


@then("the outline panel stands at the lower left")
def _lower_left(world):
    page = world.ann.page
    box = page.locator(PANEL).bounding_box()
    size = page.viewport_size
    assert box and box["y"] > size["height"] / 2 and box["x"] < size["width"] / 2, (box, size)


@then(parsers.parse('"{words}" is a heading of level 1 with the style Heading 1'))
def _level_one(world, words):
    eventually(lambda: _equal(dict(_text(world.ann.page)).get(words), "heading-1"), page=world.ann.page)


@then(parsers.parse('"{inner}" is now inside "{outer}"'))
def _inside(world, inner, outer):
    def check():
        rows = _rows(world.ann.page)
        names = [w for w, _ in rows]
        at = names.index(inner)
        parent = next(w for w, lvl in reversed(rows[:at]) if lvl < rows[at][1])
        _equal(parent, outer)

    eventually(check, page=world.ann.page)


# ----------------------------------------------------------------------------- the Heading menu
def _menu_entries(page) -> dict[str, bool]:
    """The entries of the open context menu, each with whether it can be chosen."""
    return page.evaluate(
        """() => Object.fromEntries([...document.querySelectorAll('[role=menu] [role=menuitem]')].map(e =>
              [e.textContent.trim().replace(/(Ctrl|Cmd)\\+.*$/, ''),
               !(e.disabled || e.getAttribute('aria-disabled') === 'true')]))"""
    )


@when(parsers.parse('I open the menu of "{words}" in the outline and choose {entry}'))
def _row_menu(world, words, entry):
    page = world.ann.page
    _row(page, words).click(button="right")
    page.locator("[role=menu] [role=menuitem]", has_text=re.compile(f"^{re.escape(entry)}")).first.click()


@when(parsers.parse('I open the menu of the heading "{words}" in the text'))
def _text_menu(world, words):
    page = world.ann.page
    page.keyboard.press("Escape")
    _put_caret(page, words)
    _paragraph(page, words).click(button="right")
    page.wait_for_selector("[role=menu] [role=menuitem]")


@then(parsers.parse('Promote and Demote can be chosen, and Promote is not offered for "{words}"'))
def _promote_offered(world, words):
    page = world.ann.page
    entries = _menu_entries(page)
    _equal((entries.get("Promote"), entries.get("Demote")), (True, True))
    page.keyboard.press("Escape")
    _text_menu(world, words)
    _equal(_menu_entries(page).get("Promote"), False)
    page.keyboard.press("Escape")


# ----------------------------------------------------------------------------- two people
def _ben_joins(world):
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    eventually(lambda: _equal(_headings(ben.page), _headings(world.ann.page)), page=ben.page)
    return ben


@given(parsers.parse('Ben, an editor, has "{name}" open'))
def _ben_open(world, name):  # noqa: ARG001 - Ben joins the scenario's own document
    _ben_joins(world)


@given(parsers.parse('Ben, an editor, has "{name}" open and is typing in the first paragraph under "{words}"'))
def _ben_typing_under(world, name, words):  # noqa: ARG001
    ben = _ben_joins(world)
    _put_caret(ben.page, f"{words} paragraph 1")


@given(parsers.parse('Ben, an editor, has "{name}" open and is typing at the start of "{words}"'))
def _ben_typing_at(world, name, words):  # noqa: ARG001
    ben = _ben_joins(world)
    _put_caret(ben.page, words, at_start=True)
    ben.page.keyboard.type("x")  # typing holds the words around the caret (D11) …
    ben.page.keyboard.press("Backspace")  # … and the heading keeps its words
    eventually(lambda: _equal(_headings(world.ann.page), _headings(ben.page)), page=world.ann.page)


@when(parsers.parse('Ben types "{words}"'))
def _ben_types(world, words):
    world.people["Ben"].page.keyboard.type(words)


BEN_WORDS = '"{words}" stands in the first paragraph under "{heading}", now at the end of the text, for both of us'


@then(parsers.parse(BEN_WORDS))
def _ben_words(world, words, heading):
    for person in (world.ann, world.people["Ben"]):
        page = person.page

        def check(page=page):
            mine = [w for w, _ in _text(page) if w.startswith(f"{heading} paragraph 1")]
            _equal(mine, [f"{heading} paragraph 1{words}"])
            _equal(_headings(page)[-3:], ["Methods", "Sites", "Interviews"])

        eventually(check, page=page)


@then(parsers.parse('I am told "{words}"'))
def _told(world, words):
    """The notice, with each person's name as the app shows it: the name they sign in with ("ben")."""
    for person in world.people.values():
        words = words.replace(person.name, person.name.lower())

    def check():
        told = world.ann.notices()
        assert words in told, (told, _headings(world.ann.page))

    eventually(check, page=world.ann.page)


@then("the text and the outline keep their order")
def _kept(world):
    page = world.ann.page
    _equal(_headings(page), world.sections)
    _equal([w for w, _ in _rows(page)], world.sections)


@when(parsers.parse('Ben gives the paragraph under "{words}" the style Heading 2'))
def _ben_styles(world, words):
    _style(world.people["Ben"].page, f"{words} paragraph 1", "heading-2")


@then(parsers.parse('my outline shows that paragraph indented under "{words}"'))
def _shows_new_heading(world, words):
    def check():
        rows = _rows(world.ann.page)
        at = [w for w, _ in rows].index(f"{words} paragraph 1")
        _equal(rows[at - 1], [words, 1])
        _equal(rows[at][1], 2)

    eventually(check, page=world.ann.page)
