"""Series colours from name cells: the steps of ``specs/computes/chart-series-colours.feature`` (E6.33 slice C, D1878,
D1879, D1886 to D1888).

What a person does in the panel and the menus is done on the page; what a scenario starts from (styles, cells with a
style, a chart) is put there through the document's own connection, as a colleague or an earlier session would. What
a chart draws is read off Plotly's drawing on the sheet, the slide or in the panel's preview. The scenarios of the rule
itself need no page and carry the tag of the unit test that checks them."""

from __future__ import annotations

import re

import pytest
from chart_world import PANEL, PLOT, PREVIEW, ask, corner, first_sheet, insert, insert_it, open_on_table, table, write
from conftest import Person, World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import CHART_ON_SHEET, CHART_ON_SLIDE, tab_called

from claudia_computes.chart_colours import OUTLINE, SERIES_COLOURS

scenarios("../../../claudiaoffice-log/specs/computes/chart-series-colours.feature")

#: The colours a scenario names by a word: the eight of D1864 by position, and the light yellow of "Sunny".
WORDS = dict(zip(("teal", "iris", "rose", "apricot", "brick", "blue", "olive", "plum"), SERIES_COLOURS, strict=True))
SUNNY = "#FFF59D"
CONTEXT_MENU = "[role=menu]:not(.menus [role=menu])"
#: Where a cell lies in the grid: the row headers are 52 pixels wide, the column headers 26 high, a cell 96 by 26.
CELL = (52, 26, 96, 26)


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


def me(world: World) -> Person:
    """Who acts now: Ann, unless a scenario made me someone else (a viewer)."""
    return getattr(world, "me", None) or world.ann


def hex_of(colour: str) -> str:
    """``#RRGGBB`` of a colour as Plotly or a browser writes it (``rgb(…)``, ``#rrggbb``)."""
    found = re.fullmatch(r"rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*[\d.]+)?\)", colour.strip())
    if found:
        return "#" + "".join(f"{int(found[n]):02X}" for n in (1, 2, 3))
    return colour.strip().upper()


def colour_in(words: str) -> str:
    """The colour a scenario's words name: ``green #2E7D32`` by its number, ``teal`` by its word."""
    number = re.search(r"#[0-9A-Fa-f]{6}", words)
    if number:
        return number[0].upper()
    if "light yellow" in words:
        return SUNNY
    return WORDS[words.split()[0]]


def pairs(said: str) -> dict[str, str]:
    """``Revenue is green #2E7D32, Cost is teal and Profit is iris`` as series and colours."""
    found = re.findall(r"(\w+) is ([a-z ]+?(?: #[0-9A-Fa-f]{6})?)(?=, \w+ is | and \w+ is |$)", said)
    assert found, said
    return {name: colour_in(colour) for name, colour in found}


def traces(person: Person, where: str) -> list[dict]:
    person.page.wait_for_selector(f"{where} {PLOT}", state="attached")
    return person.page.eval_on_selector(f"{where} {PLOT}", "el => JSON.parse(JSON.stringify(el.data ?? []))")


def drawn_colours(person: Person, where: str) -> dict[str, str]:
    """The colour of each series as it is drawn there, without the dark edges under lines hard to see."""
    found = {}
    for one in traces(person, where):
        if one.get("hoverinfo") == "skip":
            continue
        found[one["name"]] = hex_of(one["marker"]["color"] if one["type"] == "bar" else one["line"]["color"])
    return found


def shows_colours(person: Person, where: str, wanted: dict[str, str]) -> None:
    def there() -> None:
        drawn = drawn_colours(person, where)
        assert {name: drawn.get(name) for name in wanted} == wanted, drawn

    eventually(there)


def chart_place(world: World) -> str:
    return CHART_ON_SLIDE if getattr(world, "on_slide", False) else CHART_ON_SHEET


# ------------------------------------------------------------------------------------------------ styles and cells
def make_style(person: Person, name: str, css: dict[str, str]) -> str:
    """A style a person added, called ``name``: made on a cell out of the way, renamed, and taken off that cell."""
    styles = {one["name"]: one["id"] for one in ask(person, "styles")}
    if name in styles:
        return styles[name]
    scratch = {"sheet": first_sheet(person), "range": [99, 25, 99, 25]}
    made = ask(person, "deviate", parent="body-text", targets=[scratch], set=css)["style"]
    ask(person, "rename_style", style=made, name=name)
    ask(person, "clear_cell_style", sheet=first_sheet(person), range=[99, 25, 99, 25])
    return made


def style_id(person: Person, name: str) -> str:
    (found,) = [one["id"] for one in ask(person, "styles") if one["name"] == name]
    return found


def give(person: Person, cell: str, name: str) -> None:
    """Give a cell a style, both its slots, as Format ▸ Style does."""
    row, col = corner(cell)
    target = {"sheet": first_sheet(person), "range": [row, col, row, col]}
    ask(person, "apply_style", targets=[target], style=style_id(person, name))


def sunny(person: Person) -> None:
    make_style(person, "Sunny", {"background-color": SUNNY})


def insert_bar(person: Person) -> None:
    insert(person, table="Sales")


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region", "Revenue", "Cost" and "Profit" in A1 to D1')
def _headers(world: World) -> None:
    write(world.ann, {"A1": "Region", "B1": "Revenue", "C1": "Cost", "D1": "Profit"})


@given("below them East, 300, 200, 100 and West, 180, 120, 60")
def _rows(world: World) -> None:
    rows = [("East", "300", "200", "100"), ("West", "180", "120", "60")]
    write(world.ann, {f"{c}{r}": v for r, row in enumerate(rows, start=2) for c, v in zip("ABCD", row, strict=True)})


@given('A1:D3 is the table "Sales", and A1:D1 have the built-in style "Header"')
def _sales(world: World) -> None:
    table(world.ann, "Sales", "A1:D3")
    target = {"sheet": first_sheet(world.ann), "range": [0, 0, 0, 3]}
    ask(world.ann, "apply_style", targets=[target], style="header")


@given(parsers.re(r'I added the style "(?P<name>[^"]+)" with the background (?P<words>[a-z ]+ #[0-9A-F]{6})$'))
def _style(world: World, name: str, words: str) -> None:
    make_style(world.ann, name, {"background-color": colour_in(words)})


@given(parsers.re(r'(?P<first>[A-Z]\d) has "(?P<one>[^"]+)" and (?P<second>[A-Z]\d) has "(?P<other>[^"]+)"$'))
def _two_names(world: World, first: str, one: str, second: str, other: str) -> None:
    give(world.ann, first, one)
    give(world.ann, second, other)


# ------------------------------------------------------------------------------------------------ inserting
@when('I insert a bar chart of "Sales"')
def _insert(world: World) -> None:
    """Through the panel, as a person does; what the panel says of colours is kept for the scenario's last step."""
    ann = world.ann
    open_on_table(ann, "Sales")
    ann.page.wait_for_selector(f"{PREVIEW}[data-shows=figure] {PLOT}", state="attached")
    world.panel_said = ann.page.locator(PANEL).inner_text()
    insert_it(ann)


@given('I inserted a bar chart of "Sales"')
def _inserted(world: World) -> None:
    insert_bar(world.ann)


@then(parsers.re(r"^(?P<said>\w+ is [a-z]+(?: #[0-9A-F]{6})?(?:(?:, | and )\w+ is [a-z]+(?: #[0-9A-F]{6})?)*)$"))
def _colours(world: World, said: str) -> None:
    shows_colours(world.ann, chart_place(world), pairs(said))


@then("the legend shows the same three colours")
def _legend(world: World) -> None:
    ann = world.ann

    def there() -> None:
        legend = ann.page.eval_on_selector_all(
            f"{CHART_ON_SHEET} .legend .traces",
            "els => els.map(e => [e.querySelector('.legendtext').textContent,"
            " getComputedStyle(e.querySelector('.legendpoints path')).fill])",
        )
        drawn = drawn_colours(ann, CHART_ON_SHEET)
        assert {name: hex_of(fill) for name, fill in legend} == drawn, (legend, drawn)

    eventually(there)


@then("the panel says nothing about colours")
def _nothing_said(world: World) -> None:
    said = getattr(world, "panel_said", None)
    if said is None:  # (a chart that was there already: the panel is opened on it)
        open_on_table(world.ann, "Sales")
        said = world.ann.page.locator(PANEL).inner_text()
    assert "same colour" not in said and "hard to see" not in said, said


# ------------------------------------------------------------------------------------------- which backgrounds count
@when(parsers.re(r"I give (?P<cell>[A-Z]\d) the background (?P<words>[a-z]+ #[0-9A-F]{6}) by hand$"))
def _by_hand(world: World, cell: str, words: str) -> None:
    """A fill given by hand is a style still to name, based on the style the cell has (Header)."""
    row, col = corner(cell)
    target = {"sheet": first_sheet(world.ann), "range": [row, col, row, col]}
    ask(world.ann, "deviate", parent="header", targets=[target], set={"background-color": colour_in(words)})


@then(parsers.re(r"^(?P<name>\w+) is (?P<words>[a-z]+ #[0-9A-F]{6})$"))
def _one_colour(world: World, name: str, words: str) -> None:
    shows_colours(world.ann, chart_place(world), {name: colour_in(words)})


@given("B1 has a style I added with the background of the palette colour accent")
def _accent(world: World) -> None:
    make_style(world.ann, "Ours", {"background-color": "@accent"})
    give(world.ann, "B1", "Ours")


@when(parsers.re(r"I change the palette colour accent to (?P<words>[a-z]+ #[0-9A-F]{6})$"))
def _set_accent(world: World, words: str) -> None:
    ask(world.ann, "set_role", role="accent", colour=colour_in(words).lower())


# ------------------------------------------------------------------------------------------------ dark mode
@given('C1 has "Sunny" and I inserted a bar chart of "Sales"')
def _sunny_chart(world: World) -> None:
    sunny(world.ann)
    give(world.ann, "C1", "Sunny")
    insert_bar(world.ann)
    world.light = traces(world.ann, CHART_ON_SHEET)


@when("I switch the app to dark mode")
def _dark(world: World) -> None:
    page = world.ann.page
    page.click('.menus .title:text-is("View")')
    page.locator(".menus .drop [role^=menuitem]", has_text="Dark Mode").first.click()
    world.ann.page.wait_for_function("document.documentElement.dataset.theme === 'dark'")


@then("the chart is drawn as in light mode, on white")
def _as_in_light(world: World) -> None:
    ann = world.ann
    assert traces(ann, CHART_ON_SHEET) == world.light
    paper = ann.page.eval_on_selector(f"{CHART_ON_SHEET} {PLOT} .main-svg", "el => getComputedStyle(el).background")
    assert "255, 255, 255" in paper, paper
    (cost,) = [one for one in world.light if one["name"] == "Cost"]
    assert cost["marker"]["line"]["color"] == OUTLINE


@then('"Sunny" still has the background #FFF59D')
def _still_sunny(world: World) -> None:
    (found,) = [one for one in ask(world.ann, "styles") if one["name"] == "Sunny"]
    assert found["css"]["background-color"].upper() == SUNNY


# ------------------------------------------------------------------------------------------------ at once
@given('B1 has "Money in" and I inserted a bar chart of "Sales"')
def _money_in_chart(world: World) -> None:
    give(world.ann, "B1", "Money in")
    insert_bar(world.ann)


@when(parsers.re(r'I change the background of "(?P<name>[^"]+)" to (?P<words>[a-z]+ #[0-9A-F]{6})$'))
def _change_background(world: World, name: str, words: str) -> None:
    ask(world.ann, "change_style", style=style_id(world.ann, name), set={"background-color": colour_in(words)})


@then(parsers.re(r"(?P<name>\w+) is (?P<words>[a-z]+ #[0-9A-F]{6}) without my doing anything else$"))
def _recoloured(world: World, name: str, words: str) -> None:
    shows_colours(world.ann, CHART_ON_SHEET, {name: colour_in(words)})


@given('Bob has "sales" open as an editor, and I inserted a bar chart of "Sales"')
def _bob(world: World) -> None:
    bob = world.join("Bob")
    world.ann.share(bob, "editor")
    bob.open()
    bob.wait_until_open()
    world.bob = bob
    insert_bar(world.ann)


@when(parsers.re(r'Bob gives (?P<cell>[A-Z]\d) the style "(?P<name>[^"]+)"$'))
def _bob_gives(world: World, cell: str, name: str) -> None:
    give(world.bob, cell, name)


@then(parsers.re(r"in my window (?P<name>\w+) is (?P<words>[a-z]+ #[0-9A-F]{6}) at once$"))
def _in_my_window(world: World, name: str, words: str) -> None:
    shows_colours(world.ann, CHART_ON_SHEET, {name: colour_in(words)})


@given('the chart panel is open on "Sales"')
def _panel_open(world: World) -> None:
    open_on_table(world.ann, "Sales")


@when(parsers.re(r'I give (?P<cell>[A-Z]\d) the style "(?P<name>[^"]+)"$'))
@given(parsers.re(r'I gave (?P<cell>[A-Z]\d) the style "(?P<name>[^"]+)"$'))
def _give(world: World, cell: str, name: str) -> None:
    give(world.ann, cell, name)


@then(parsers.re(r"the preview shows (?P<name>\w+) (?P<words>[a-z]+ #[0-9A-F]{6})$"))
def _preview_shows(world: World, name: str, words: str) -> None:
    shows_colours(world.ann, PREVIEW, {name: colour_in(words)})


@when("I undo")
def _undo(world: World) -> None:
    world.ann.page.locator("[role=grid]").focus()
    world.ann.page.keyboard.press("Control+z")


@then(parsers.re(r"(?P<name>\w+) is (?P<colour>[a-z]+) again$"))
def _again(world: World, name: str, colour: str) -> None:
    shows_colours(world.ann, CHART_ON_SHEET, {name: WORDS[colour]})


@given('I inserted a bar chart of "Sales" on a new slide')
def _on_slide(world: World) -> None:
    ann = world.ann
    definition = {"subplots": [{"source": {"named": _name_id(ann, "Sales")}, "kind": "bar"}]}
    ask(ann, "insert_chart", definition=definition, show_as="slide", place={"after": first_sheet(ann)})
    tab_called(ann, "Slide 1").click()
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")
    world.on_slide = True


def _name_id(person: Person, name: str) -> str:
    (found,) = [one["id"] for one in ask(person, "names")["names"] if one["name"] == name]
    return found


@then(parsers.re(r"on the slide (?P<name>\w+) is (?P<words>[a-z]+ #[0-9A-F]{6})$"))
def _on_the_slide(world: World, name: str, words: str) -> None:
    shows_colours(world.ann, CHART_ON_SLIDE, {name: colour_in(words)})


# ------------------------------------------------------------------------------------------------ the menu
def right_click(person: Person, cell: str) -> None:
    row, col = corner(cell)
    left, top, width, height = CELL
    position = {"x": left + col * width + width / 2, "y": top + row * height + height / 2}
    person.page.locator(".viewport").first.click(button="right", position=position)
    person.page.wait_for_selector(CONTEXT_MENU)


def menu_lines(person: Person) -> list[str]:
    return [line.strip() for line in person.page.locator(f"{CONTEXT_MENU} [role^=menuitem]").all_inner_texts()]


@given(parsers.re(r'I added the style "(?P<name>[^"]+)"$'))
def _added(world: World, name: str) -> None:
    make_style(world.ann, name, {"background-color": "#2E7D32"})


@given(parsers.re(r'I added the style "(?P<name>[^"]+)" and (?P<cell>[A-Z]\d) has it$'))
def _added_and_has(world: World, name: str, cell: str) -> None:
    make_style(world.ann, name, {"background-color": "#2E7D32"})
    give(world.ann, cell, name)


@given(parsers.re(r'(?P<cell>[A-Z]\d) says "(?P<words>[^"]+)"$'))
def _says(world: World, cell: str, words: str) -> None:
    write(world.ann, {cell: words})


@given(parsers.re(r"(?P<cell>[A-Z]\d) holds (?P<formula>=SQL\(.+\))$"))
def _sql(world: World, cell: str, formula: str) -> None:
    write(world.ann, {cell: formula})


@given('I am a viewer of "sales"')
def _viewer(world: World) -> None:
    vera = world.join("Vera")
    world.ann.share(vera, "viewer")
    vera.open()
    vera.wait_until_open()
    world.me = vera


@given('the app speaks German, and I added the style "Umsatz"')
def _german(world: World) -> None:
    ann = world.ann
    make_style(ann, "Umsatz", {"background-color": "#2E7D32"})
    ann.page.evaluate("localStorage.setItem('claudia:locale', 'de')")
    ann.type_login()  # the front page, now in German
    ann.page.press("input[name=password]", "Enter")
    ann.wait_until_open()


@when(parsers.re(r"I right-click (?P<cell>[A-Z]\d)$"))
def _right(world: World, cell: str) -> None:
    right_click(me(world), cell)


@then(parsers.re(r'the first entry of the menu is "(?P<entry>[^"]+)"$'))
def _first_entry(world: World, entry: str) -> None:
    def there() -> None:
        lines = menu_lines(me(world))
        assert lines[:1] == [entry], lines

    eventually(there)


@then(parsers.re(r'the menu has no entry "(?P<entry>[^"]+)"$'))
def _no_entry(world: World, entry: str) -> None:
    lines = menu_lines(me(world))
    assert lines and entry not in lines, lines


@when("I choose it")
def _choose_it(world: World) -> None:
    me(world).page.locator(f"{CONTEXT_MENU} [role^=menuitem]").first.click()


@when(parsers.re(r'I right-click (?P<cell>[A-Z]\d) and choose "(?P<entry>[^"]+)"$'))
def _right_and_choose(world: World, cell: str, entry: str) -> None:
    right_click(world.ann, cell)
    world.ann.page.locator(f"{CONTEXT_MENU} [role^=menuitem]", has_text=entry).first.click()


@then(parsers.re(r'(?P<cell>[A-Z]\d) has the style "(?P<name>[^"]+)" and the history says "(?P<said>[^"]+)"$'))
def _has_style(world: World, cell: str, name: str, said: str) -> None:
    ann = world.ann
    row, col = corner(cell)

    def there() -> None:
        found = ask(ann, "cell_style_at", sheet=first_sheet(ann), row=row, col=col)
        assert found["box"]["style"] == found["words"]["style"] == style_id(ann, name), found

    eventually(there)
    assert ask(ann, "log")[-1]["label"] == said


# ------------------------------------------------------------------------------------------------ print
@given('C1 has "Sunny", D1 has "Money in", and I inserted a bar chart of "Sales"')
def _print_chart(world: World) -> None:
    sunny(world.ann)
    give(world.ann, "C1", "Sunny")
    give(world.ann, "D1", "Money in")
    insert_bar(world.ann)


@when("I open the print preview")
def _print_preview(world: World) -> None:
    world.ann.menu("File", "Print…")
    world.ann.page.wait_for_selector("[data-testid=print-preview]")
    world.ann.page.wait_for_selector("[data-testid=print-print]:not([disabled])", timeout=30000)


@then("Cost is light yellow with a dark outline and Profit is green #2E7D32")
def _printed(world: World) -> None:
    """The page draws the chart's picture as its own shapes: a light yellow shape with a dark edge, and a green one."""
    shapes = world.ann.page.eval_on_selector_all(
        "[data-testid=print-pages] .page svg path",
        "els => els.map(e => [e.getAttribute('fill') ?? e.style.fill, e.getAttribute('stroke') ?? e.style.stroke])",
    )
    painted = {(hex_of(fill or ""), hex_of(stroke or "")) for fill, stroke in shapes}
    assert any(fill == SUNNY and stroke == OUTLINE for fill, stroke in painted), painted
    assert any(fill == "#2E7D32" for fill, _ in painted), painted
