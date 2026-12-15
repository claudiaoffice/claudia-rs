""" "Move to Sheet": the steps of ``claudiaoffice-log/specs/computes/move-to-sheet.feature`` (UX-119, D1867 to D1869).

What a person does is done on the page: the object menu, undo, the tabs, the keyboard. What a scenario only starts from
(numbers in cells, a query, a name that is gone) is put there through the document's own connection.
Where a chart is, is read off the page: its corner is the corner of a cell by the headers of its column and row."""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field

import pytest
from conftest import Person, World, eventually
from fonts_world import connected
from pytest_bdd import given, parsers, scenarios, then, when
from test_charts import define_table, drawn
from test_computes_slides import (
    CHART_ON_SLIDE,
    FRAME_SLACK_PX,
    OBJECT_MENU,
    SLIDE,
    assert_close,
    box_in,
    drag,
    menu_entries,
    open_chart_panel,
    pick_tab,
    quoted,
    shown_tab,
    tab_called,
    tab_names,
    type_cells,
)
from test_names import REFERENCES, leave_chat, reference_in_chat
from things import insert_picture

from claudia_computes.refs import column_index
from claudia_computes.testing import chart_definition

scenarios("../../../claudiaoffice-log/specs/computes/move-to-sheet.feature")

PLOT = ".js-plotly-plot"
MOST_TABS = 40  # the menu has fewer entries than this
MOVED = "Move to sheet"
DESCRIPTION = "Sales by region"


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


@dataclass
class Scene:
    """What a scenario remembers between its steps."""

    chart: str = "Sales"  # the chart "the chart" is
    style: str | None = None  # the style I chose for it
    on_slide: dict | None = None  # where the chart was on its slide, and how big
    entries: list[str] = field(default_factory=list)  # the history before the move
    numbers: object = None  # the numbers of D1:H3


@pytest.fixture
def scene() -> Scene:
    return Scene()


def _assert(ok: object, what: str) -> None:
    assert ok, what


def _equal(got: object, want: object) -> None:
    assert got == want, f"{got!r} is not {want!r}"


# ------------------------------------------------------------------------------------------------ what the document has
def ask(person: Person, method: str, **params):
    return connected(person, (method, params))[0]


def tabs_by_name(person: Person) -> dict[str, dict]:
    return {tab["name"]: tab for tab in ask(person, "tabs")}


def sheet_id(person: Person, name: str = "Sheet1") -> str:
    return tabs_by_name(person)[name]["id"]


def object_called(person: Person, name: str) -> tuple[dict, dict]:
    """The object called ``name`` and the tab it is on."""
    for tab in tabs_by_name(person).values():
        params = {tab["kind"]: tab["id"]}
        for obj in ask(person, "slide" if tab["kind"] == "slide" else "objects", **params)["objects"]:
            if obj.get("name") == name:
                return obj, tab
    raise AssertionError(f"there is no object called {name}")


def corner(cell: str) -> tuple[int, int]:
    letters, row = re.fullmatch(r"([A-Z]+)(\d+)", cell).groups()
    return int(row) - 1, column_index(letters)


def area(cells: str) -> tuple[int, int, int, int]:
    first, last = cells.split(":")
    return (*corner(first), *corner(last))


def write_numbers(person: Person, sheet: str, cells: str) -> None:
    row0, col0, row1, col1 = area(cells)
    typed = [
        {"row": r, "col": c, "input": str(r + c + 1)} for r in range(row0, row1 + 1) for c in range(col0, col1 + 1)
    ]
    ask(person, "set_cells", sheet=sheet_id(person, sheet), cells=typed)


def definition(person: Person, cells: str) -> dict:
    row0, col0, row1, col1 = area(cells)
    sheet = sheet_id(person)
    at = {"sheet": sheet, "row_abs": False, "col_abs": False}
    span = {"first": {"row": row0, "col": col0, **at}, "last": {"row": row1, "col": col1, **at}}
    return chart_definition(range=span, series_in="columns", title="")


def has_notice(person: Person, *words: str) -> None:
    eventually(lambda: _assert(any(all(w in n for w in words) for n in person.notices()), str(person.notices())))


# ------------------------------------------------------------------------------------------------ what the page shows
def on_tab(person: Person, name: str) -> None:
    if shown_tab(person)[1] != name:
        pick_tab(person, name)
    eventually(lambda: _equal(shown_tab(person)[1], name))


def shown_chart(person: Person, name: str) -> str:
    """The chart called ``name``, on the tab it is on: what finds it on the page."""
    obj, tab = object_called(person, name)
    on_tab(person, tab["name"])
    where = f"{SLIDE} .obj.chart[data-id={obj['id']}]" if tab["kind"] == "slide" else f"[data-object={obj['id']}]"
    person.page.wait_for_selector(f"{where} {PLOT}", state="attached")
    return where


def open_menu_of(person: Person, selector: str) -> None:
    """Right-click a chart left of the middle of its plot (its margins take no press, its middle may be covered)."""
    box = box_of(person, selector)
    at = {"x": box["width"] * 0.15, "y": box["height"] * 0.5}
    person.page.locator(selector).first.click(button="right", position=at)
    person.page.wait_for_selector(OBJECT_MENU)


def choose(person: Person, scene: Scene, entry: str, name: str) -> None:
    where = shown_chart(person, name)
    scene.entries = history(person)
    open_menu_of(person, where)
    person.page.locator(f"{OBJECT_MENU} [role=menuitem]", has_text=entry).click()
    person.page.wait_for_selector(OBJECT_MENU, state="detached")


def moved(person: Person, name: str, kind: str) -> None:
    """Wait until the chart is on a tab of that kind, and the tab is shown."""

    def there() -> None:
        _, tab = object_called(person, name)
        _equal((tab["kind"], shown_tab(person)), (kind, (kind, tab["name"])))

    eventually(there)


def history(person: Person) -> list[str]:
    return [e.splitlines()[1].strip() for e in person.page.locator("ol.log > li.entry").all_inner_texts()]


def box_of(person: Person, selector: str) -> dict:
    box = person.page.locator(selector).first.bounding_box()
    assert box, f"{selector} is not on the screen"
    return box


def has_corner_at(person: Person, name: str, sheet: str, cell: str, size: tuple[int, int] = (480, 300)) -> str:
    """The sheet is shown, and the corner of the chart on it is the corner of the cell by the headers."""
    eventually(lambda: _equal(shown_tab(person), ("sheet", sheet)))
    obj, tab = object_called(person, name)
    assert tab["name"] == sheet
    where = f"[data-object={obj['id']}]"
    person.page.wait_for_selector(f"{where} {PLOT}", state="attached")
    letters, row = re.fullmatch(r"([A-Z]+)(\d+)", cell).groups()
    column = person.page.locator(".colhead").get_by_text(letters, exact=True)
    line = person.page.locator(".rowhead").get_by_text(row, exact=True)

    def there() -> None:
        chart, across, down = box_of(person, where), column.bounding_box(), line.bounding_box()
        assert across and down, f"{cell} is not in view"
        got = {"x": chart["x"], "y": chart["y"], "w": chart["width"], "h": chart["height"]}
        assert_close(got, {"x": across["x"], "y": down["y"], "w": size[0], "h": size[1]})

    eventually(there)
    return where


def is_in_view(person: Person, where: str) -> None:
    chart, grid = box_of(person, where), box_of(person, ".viewport")
    for start, length in (("x", "width"), ("y", "height")):
        assert chart[start] >= grid[start] - FRAME_SLACK_PX
        assert chart[start] + chart[length] <= grid[start] + grid[length] + FRAME_SLACK_PX


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region" and "Amount" in A1 and B1, and East 300, West 120 and North 70 below them')
def _sales(world: World) -> None:
    type_cells(world.ann, {"A1": "Region", "B1": "Amount", "A2": "East", "B2": "300", "A3": "West", "B3": "120"})
    type_cells(world.ann, {"A4": "North", "B4": "70"})
    world.ann.page.locator(".cell", has_text=re.compile("^70$")).wait_for(timeout=5000)


def add_sheet(person: Person, name: str) -> None:
    before = shown_tab(person)[1]
    person.page.click(".foot .add")
    dialog = person.page.locator(".modal input")
    dialog.fill(name)
    dialog.press("Enter")
    tab_called(person, name).wait_for(timeout=5000)
    on_tab(person, before)  # a new sheet is shown as it is made; the scenario goes on from where it was


@given(parsers.parse('there is a second sheet "{name}"'))
@given(parsers.parse('there is a third sheet "{name}" with nothing on it'))
def _another_sheet(world: World, name: str) -> None:
    add_sheet(world.ann, name)


@given(parsers.parse('there is a second sheet "{name}" with numbers in {cells}'))
def _sheet_with_numbers(world: World, name: str, cells: str) -> None:
    add_sheet(world.ann, name)
    write_numbers(world.ann, name, cells)


@given(parsers.re(r"Sheet1 also has numbers in (?P<cells>\w+:\w+)(?:, its last three columns)?"))
@given(parsers.re(r"(?P<cells>\w+:\w+) of Sheet1 has numbers"))
def _numbers(world: World, scene: Scene, cells: str) -> None:
    write_numbers(world.ann, "Sheet1", cells)
    scene.numbers = cells, numbers_in(world.ann, cells)


def numbers_in(person: Person, cells: str):
    row0, col0, row1, col1 = area(cells)
    return ask(person, "cells", sheet=sheet_id(person), row0=row0, col0=col0, row1=row1, col1=col1)["cells"]


ROWS_OF_TOP = " UNION ALL ".join(f"SELECT 'r{n}' AS What, {n} AS Low, {n * 2} AS High" for n in range(1, 6))


@given(parsers.parse('there is a second sheet "{name}" with the result "{result}" of a SQL query in B3:D8'))
def _query(world: World, name: str, result: str) -> None:
    add_sheet(world.ann, name)
    ask(world.ann, "define_sql", sheet=sheet_id(world.ann, name), row=2, col=1, query=ROWS_OF_TOP, name=result)

    def filled() -> None:
        _equal(
            [n["region"] for n in ask(world.ann, "names")["names"] if n["name"] == result],
            [{"sheet": sheet_id(world.ann, name), "row0": 2, "col0": 1, "row1": 7, "col1": 3}],
        )

    eventually(filled)


@given("the query in B3 now fails")
def _query_fails(world: World) -> None:
    ann = world.ann
    ask(ann, "define_sql", sheet=sheet_id(ann, "Costs"), row=2, col=1, query="SELECT nothing FROM nowhere", name="Top")
    eventually(lambda: _equal([n["region"] for n in ask(ann, "names")["names"] if n["name"] == "Top"], [None]))


@given(parsers.re(r'A1:B4 is the table "(?P<name>\w+)"(?:, which grows)?'))
def _table(world: World, name: str) -> None:
    define_table(world.ann, name)


@given(parsers.parse('I deleted the name "{name}"'))
def _delete_name(world: World, name: str) -> None:
    ask(world.ann, "remove_name", name=name)


@given("I typed South and 90 in the row below the table")
def _grow(world: World) -> None:
    on_tab(world.ann, "Sheet1")
    type_cells(world.ann, {"A5": "South", "B5": "90"})


@given("the only tab is a slide with a chart whose source is gone")
def _only_a_slide(world: World) -> None:
    ann = world.ann
    insert_as_slide(ann, "Sales", '"Regions"', None)
    ask(ann, "remove_name", name="Regions")
    ann.page.route_web_socket(re.compile("/ws$"), without_sheets)
    ann.page.reload()
    ann.open()
    pick_tab(ann, "Slide 1")
    ann.page.wait_for_selector(CHART_ON_SLIDE)
    eventually(lambda: _equal(tab_names(ann), ["Slide 1"]))


def without_sheets(socket) -> None:
    """The page is told that the workbook has no sheet. No client can take a workbook's first sheet away (UX-68), so
    this is the one way to see the page in such a workbook; that the server refuses is the unit test's."""
    server = socket.connect_to_server()
    asked: dict[int, str] = {}

    def sent(frame) -> None:
        request = json.loads(frame)
        asked[request["id"]] = request["method"]
        server.send(frame)

    def received(frame) -> None:
        answer = json.loads(frame)
        if answer.get("ok") and asked.get(answer.get("id")) == "sheets":
            answer["result"] = []
        if answer.get("ok") and asked.get(answer.get("id")) == "tabs":
            answer["result"] = [tab for tab in answer["result"] if tab["kind"] != "sheet"]
        socket.send(json.dumps(answer))

    socket.on_message(sent)
    server.on_message(received)


# ------------------------------------------------------------------------------------------------ charts
def insert_as_slide(person: Person, name: str, source: str, after: str | None) -> None:
    """Insert ▸ Chart… of cells of Sheet1, or of a name, as a slide, after the tab ``after`` if it says one."""
    by_name = quoted(source)
    on_tab(person, "Sheet1")
    open_chart_panel(person, "A1:B4" if by_name else source)
    panel = person.page.locator(".chart-panel")
    if by_name:
        (chosen,) = [one for one in ask(person, "names")["names"] if one["name"] == by_name[0]]
        panel.get_by_label("Source").select_option(f"name:{chosen['id']}")
    if after:
        pick_tab(person, after)
        eventually(lambda: _equal(shown_tab(person)[1], after))
    panel.get_by_role("radio", name="A slide").check()
    panel.get_by_label("Name of the chart").fill(name)
    panel.locator("button[type=submit]:enabled").click()
    panel.wait_for(state="detached")
    person.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")


@given(
    parsers.re(
        r'I inserted a bar chart "(?P<name>[^"]+)" of (?P<source>"[^"]+"|\w+:\w+)(?: of Sheet1)? as a slide'
        r'(?: after "(?P<after>[^"]+)")?$'
    )
)
def _inserted(world: World, scene: Scene, name: str, source: str, after: str | None) -> None:
    insert_as_slide(world.ann, name, source, after)
    if name != "Other":
        scene.chart = name


@given('I inserted the bar charts "Sales" and "More sales" of A1:B4, each as a slide')
def _two_slides(world: World) -> None:
    for name in ("Sales", "More sales"):
        insert_as_slide(world.ann, name, "A1:B4", None)


@given(parsers.parse('the slide "Slide 1" has the charts "Sales" and "More sales" of A1:B4'))
def _two_on_a_slide(world: World) -> None:
    ann = world.ann
    insert_as_slide(ann, "Sales", "A1:B4", None)
    put_on_slide(ann, "More sales")


def put_on_slide(person: Person, name: str) -> None:
    place = {"slide": sheet_id(person, "Slide 1")}
    ask(person, "insert_chart", definition=definition(person, "A1:B4"), show_as="on_slide", name=name, place=place)


def put_on_sheet(person: Person, name: str, sheet: str, cell: str, w: int, h: int) -> None:
    row, col = corner(cell)
    place = {"sheet": sheet_id(person, sheet), "row": row, "col": col, "w": w, "h": h}
    ask(person, "insert_chart", definition=definition(person, "A1:B4"), show_as="sheet", name=name, place=place)


@given(parsers.parse('a bar chart "{name}" of A1:B4 floats on Sheet1 at {cell}, {w:d} wide and {h:d} high'))
def _floats_at(world: World, scene: Scene, name: str, cell: str, w: int, h: int) -> None:
    put_on_sheet(world.ann, name, "Sheet1", cell, w, h)
    scene.chart = name


@given(parsers.re(r'a bar chart "(?P<name>[^"]+)" of A1:B4 floats on (?P<sheet>Sheet1)$'))
@given(parsers.re(r'a bar chart "(?P<name>[^"]+)" of A1:B4 of Sheet1 floats on "(?P<sheet>[^"]+)"$'))
def _floats(world: World, scene: Scene, name: str, sheet: str) -> None:
    put_on_sheet(world.ann, name, sheet, "D2", 480, 300)
    scene.chart = name


@given("I made the chart half as wide on the slide")
def _half_as_wide(world: World, scene: Scene) -> None:
    ann = world.ann
    where = shown_chart(ann, scene.chart)
    chart = ann.page.locator(where)
    chart.click()
    ann.page.wait_for_selector(f"{where}.selected")
    width = box_of(ann, where)["width"]
    drag(ann, f"{SLIDE} [data-handle=e]", -width / 2, 0)
    eventually(lambda: _assert(abs(box_of(ann, where)["width"] - width / 2) <= FRAME_SLACK_PX, "half as wide"))
    scene.on_slide = box_in(ann, where, SLIDE)


@given(parsers.parse('the chart has the description "{words}" and a style I chose'))
def _described(world: World, scene: Scene, words: str) -> None:
    ann = world.ann
    obj, _ = object_called(ann, scene.chart)
    ask(ann, "name_and_describe", id=obj["id"], name=scene.chart, description=words)
    ask(ann, "deviate", parent=obj["style"], targets=[{"object": obj["id"]}], set={"background-color": "#eeeeff"})
    scene.style = object_called(ann, scene.chart)[0]["style"]
    assert scene.style != obj["style"]


@then("the chart still has that description and that style")
def _still_described(world: World, scene: Scene) -> None:
    ann = world.ann
    moved(ann, scene.chart, "sheet")
    obj, _ = object_called(ann, scene.chart)
    _equal(obj["style"], scene.style)
    _equal(ask(ann, "thing_details", id=obj["id"])["description"], DESCRIPTION)
    # what a screen reader hears of it says it: its name, and its description (UX-126: no longer in its name)
    said = ann.page.locator(f"[data-object={obj['id']}]").evaluate(
        """e => [e.getAttribute('aria-label') || '', ...(e.getAttribute('aria-describedby') || '').split(' ')
                 .filter(Boolean).map(id => document.getElementById(id)?.textContent || '')].join(' ')"""
    )
    assert DESCRIPTION in said, said


# ------------------------------------------------------------------------------ the slide's other things
def add_text(person: Person, words: str) -> None:
    page = person.page
    on_tab(person, "Slide 1")
    page.click("[data-tool=text]")
    box = page.locator(f"{SLIDE} .obj.text")
    box.wait_for(timeout=5000)
    box.dblclick()
    page.wait_for_selector("[data-testid=paragraph-editor]")
    page.keyboard.type(words)
    page.keyboard.press("Enter")
    eventually(lambda: _assert(words in box.inner_text(), "the words are in the text box"))
    page.keyboard.press("Escape")
    # in the bottom right corner, so that the left of the chart is free for a press
    slide = box_of(person, SLIDE)
    drag(person, f"{SLIDE} .obj.text", slide["width"] * 0.6, slide["height"] * 0.6)


@given(parsers.parse('I added a text box saying "{words}" to the slide'))
def _text_box(world: World, words: str) -> None:
    add_text(world.ann, words)


@given("I added a text box, a rectangle and a picture to the slide")
def _three_things(world: World) -> None:
    ann = world.ann
    add_text(ann, "Note")
    ann.page.click("button.tool[aria-label=Rectangle]")
    ann.page.wait_for_selector(f"{SLIDE} .obj.shape")
    insert_picture(ann)
    ann.page.wait_for_selector(f"{SLIDE} .obj.image")
    drag(ann, f"{SLIDE} .obj.image", box_of(ann, SLIDE)["width"] * 0.6, 0)  # off the rectangle


@given('on the slide "Slide 1" the chart "Sales" lies over a rectangle and under a text box')
def _between(world: World, scene: Scene) -> None:
    ann = world.ann
    insert_as_slide(ann, "Other", "A1:B4", None)  # the slide is made for it, and then it goes
    slide = sheet_id(ann, "Slide 1")
    ask(ann, "add_object", slide=slide, x=10, y=10, w=400, h=200, kind="shape", shape="rectangle")
    put_on_slide(ann, "Sales")
    ask(ann, "add_object", slide=slide, x=800, y=500, w=400, h=200, kind="text")
    ask(ann, "remove_object", id=object_called(ann, "Other")[0]["id"])
    eventually(lambda: _equal(stack(ann), ["shape", "chart", "text"]))


def stack(person: Person) -> list[str]:
    """What lies on the slide shown, the bottom one first (the page lists the front one first, D1740)."""
    return person.page.eval_on_selector_all(
        f"{SLIDE} .obj",
        "els => els.map(e => ['chart', 'text', 'shape', 'image'].find(k => e.classList.contains(k))).reverse()",
    )


# ------------------------------------------------------------------------------------------------ choosing it
@when("I open the object menu of the chart")
def _open_menu(world: World, scene: Scene) -> None:
    open_menu_of(world.ann, shown_chart(world.ann, scene.chart))


@then(parsers.parse('it offers "{offered}" and not "{other}"'))
def _offers(world: World, offered: str, other: str) -> None:
    entries = menu_entries(world.ann)
    assert entries[-1] == offered and other not in entries, entries


@then(parsers.parse('"{entry}" is greyed and says "{why}"'))
def _greyed(world: World, entry: str, why: str) -> None:
    row = world.ann.page.locator(f"{OBJECT_MENU} li", has_text=entry)
    assert row.locator("button").is_disabled()
    _equal(row.get_attribute("title"), why)
    _equal(row.locator("button").get_attribute("aria-description"), why)


@when(parsers.re(r'I choose "Move to Sheet" in the object menu of (?:the chart)?(?: ?"(?P<name>[^"]+)")?$'))
def _move(world: World, scene: Scene, name: str | None) -> None:
    scene.chart = name or scene.chart
    choose(world.ann, scene, "Move to Sheet", scene.chart)


@when(
    parsers.re(
        r'I choose "Move to Slide" and then "Move to Sheet" in the object menu of the chart(?: "(?P<name>[^"]+)")?$'
    )
)
def _there_and_back(world: World, scene: Scene, name: str | None) -> None:
    scene.chart = name or scene.chart
    choose(world.ann, scene, "Move to Slide", scene.chart)
    moved(world.ann, scene.chart, "slide")
    choose(world.ann, scene, "Move to Sheet", scene.chart)
    moved(world.ann, scene.chart, "sheet")


@when(parsers.parse('I choose "Move to Sheet" for "{first}", then for "{second}"'))
def _move_both(world: World, scene: Scene, first: str, second: str) -> None:
    for name in (first, second):
        choose(world.ann, scene, "Move to Sheet", name)
        moved(world.ann, name, "sheet")


@when('I select the chart, open its menu and choose "Move to Sheet", using the keyboard alone')
def _by_keyboard(world: World) -> None:
    keyboard = world.ann.page.keyboard
    keyboard.press("Control+Alt+PageDown")
    world.ann.page.wait_for_selector(f"{CHART_ON_SLIDE}.selected")
    keyboard.press("ContextMenu")
    world.ann.page.wait_for_selector(OBJECT_MENU)
    for _ in range(MOST_TABS):  # Down, not Tab: Tab leaves a menu (its entries rove, UX-138)
        if "Move to Sheet" in (world.ann.page.evaluate("document.activeElement.textContent") or "").strip()[:20]:
            break
        keyboard.press("ArrowDown")
    else:
        raise AssertionError('the keys never came to "Move to Sheet" in the menu')
    keyboard.press("Enter")


# ------------------------------------------------------------------------------------------------ where it is
@then(parsers.re(r'"?(?P<sheet>\w+)"? is shown$'))
def _shown(world: World, sheet: str) -> None:
    eventually(lambda: _equal(shown_tab(world.ann), ("sheet", sheet)))


@then(
    parsers.re(
        r'the chart "(?P<name>[^"]+)" floats on "?(?P<sheet>\w+)"? with its top left corner at (?P<cell>[A-Z]+\d+)'
        r"(?:, 480 wide and 300 high|, over the cells)?$"
    )
)
@then(parsers.re(r'"?(?P<sheet>\w+)"? is shown, with the chart "(?P<name>[^"]+)" at (?P<cell>[A-Z]+\d+)$'))
def _at(world: World, name: str, sheet: str, cell: str) -> None:
    has_corner_at(world.ann, name, sheet, cell)


@then(
    parsers.parse('the chart "{name}" floats on Sheet1 with its top left corner at {cell}, and all of it can be seen')
)
def _at_and_seen(world: World, name: str, cell: str) -> None:
    is_in_view(world.ann, has_corner_at(world.ann, name, "Sheet1", cell))


@then(
    parsers.re(r'"?(?P<sheet>\w+)"? is shown, with the chart(?: "(?P<name>[^"]+)")? on it(?P<size>, 480 wide and.*)?$')
)
def _on_it(world: World, scene: Scene, sheet: str, name: str | None) -> None:
    ann = world.ann
    eventually(lambda: _equal(shown_tab(ann), ("sheet", sheet)))
    where = shown_chart(ann, name or scene.chart)
    assert_close({k: box_of(ann, where)[k] for k in ("width", "height")}, {"width": 480, "height": 300})
    is_in_view(ann, where)


@then(parsers.re(r'"Sales" is at D1 and "More sales" is at E2, in front of it'))
def _both(world: World) -> None:
    ann = world.ann
    under = has_corner_at(ann, "Sales", "Sheet1", "D1")
    over = has_corner_at(ann, "More sales", "Sheet1", "E2")
    front = box_of(ann, over)
    assert ann.page.evaluate(
        "([x, y, over]) => !!document.elementFromPoint(x, y).closest(over)", [front["x"] + 40, front["y"] + 40, over]
    )
    assert ann.page.locator(under).is_visible()


@then("D1:H3 still has its numbers")
def _numbers_stay(world: World, scene: Scene) -> None:
    cells, before = scene.numbers
    _equal(numbers_in(world.ann, cells), before)


@then("the chart is in view and selected")
def _selected(world: World, scene: Scene) -> None:
    ann = world.ann
    moved(ann, scene.chart, "sheet")
    where = shown_chart(ann, scene.chart)
    ann.page.wait_for_selector(f"{where}.selected")
    is_in_view(ann, where)
    eventually(lambda: _assert(ann.page.evaluate("document.activeElement?.role === 'grid'"), "the sheet has the focus"))


@when("I press Delete")
def _delete(world: World) -> None:
    world.ann.page.keyboard.press("Delete")


@then("Sheet1 has no chart")
def _no_chart(world: World) -> None:
    on_tab(world.ann, "Sheet1")
    world.ann.page.wait_for_selector("[role=grid]")
    eventually(lambda: _equal(world.ann.page.locator("[data-object]").count(), 0))


@then(parsers.re(r'the tabs read (?P<names>"[^"]+"(?:, "[^"]+")*)$'))
def _tabs_read(world: World, names: str) -> None:
    eventually(lambda: _equal(tab_names(world.ann), quoted(names)))


@then(parsers.parse('the slide "{name}" shows the chart at the place and in the size it had'))
def _back_on_slide(world: World, scene: Scene, name: str) -> None:
    ann = world.ann
    on_tab(ann, name)
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")
    assert scene.on_slide is not None
    eventually(lambda: assert_close(box_in(ann, CHART_ON_SLIDE, SLIDE), scene.on_slide))


@then(parsers.parse('the slide "Slide 1" shows only the text box "{words}"'))
def _only_text(world: World, words: str) -> None:
    on_tab(world.ann, "Slide 1")
    eventually(lambda: _equal(stack(world.ann), ["text"]))
    assert words in world.ann.page.locator(f"{SLIDE} .obj.text").inner_text()


@then(parsers.parse('the slide "Slide 1" shows only "{name}"'))
def _only_chart(world: World, name: str) -> None:
    obj, _ = object_called(world.ann, name)
    on_tab(world.ann, "Slide 1")
    eventually(lambda: _equal(stack(world.ann), ["chart"]))
    assert world.ann.page.locator(f"{SLIDE} .obj").get_attribute("data-id") == obj["id"]


@then("the chart lies over the rectangle and under the text box")
def _lies_between(world: World) -> None:
    on_tab(world.ann, "Slide 1")
    eventually(lambda: _equal(stack(world.ann), ["shape", "chart", "text"]))


@then('the object menu of none of the three offers "Move to Sheet"')
def _not_offered(world: World) -> None:
    page = world.ann.page
    for kind in ("text", "shape", "image"):
        page.keyboard.press("Escape")
        thing = page.locator(f"{SLIDE} .obj.{kind}")
        box = box_of(world.ann, f"{SLIDE} .obj.{kind}")
        page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2, button="right")
        # the chart lies there too, so the list of what lies there opens, whose rows have the menus (D1742)
        page.locator(f"[data-row={thing.get_attribute('data-id')}]").first.click(button="right")
        page.wait_for_selector(OBJECT_MENU)
        assert "Move to Sheet" not in menu_entries(world.ann)
        page.keyboard.press("Escape")
        page.wait_for_selector(OBJECT_MENU, state="detached")
        page.keyboard.press("Escape")


# ------------------------------------------------------------------------------------------------ what it shows
@when(parsers.parse("I change {cell} to {value:d}"))
def _change(world: World, scene: Scene, cell: str, value: int) -> None:
    moved(world.ann, scene.chart, "sheet")
    type_cells(world.ann, {cell: str(value)})


@then(parsers.parse('the bar of East in the chart "{name}" is {height:d} high'))
def _east(world: World, name: str, height: int) -> None:
    where = shown_chart(world.ann, name)
    eventually(lambda: _equal(drawn(world.ann, where)[0], ("East", height)))


@then("the chart shows a bar for South")
def _south(world: World, scene: Scene) -> None:
    where = shown_chart(world.ann, scene.chart)
    eventually(lambda: _assert(("South", 90) in drawn(world.ann, where), "a bar for South"))


@then("the chart is empty, as it was on the slide")
def _empty(world: World, scene: Scene) -> None:
    where = shown_chart(world.ann, scene.chart)
    eventually(lambda: _equal(drawn(world.ann, where), []))


# ------------------------------------------------------------------------------ undo, history, the chat
def undo(person: Person) -> None:
    person.page.keyboard.press("Escape")  # nothing selected: undo is the document's
    person.menu("Edit", "Undo")


@when("I undo")
def _undo(world: World, scene: Scene) -> None:
    undo(world.ann)


@when("I undo and redo")
def _undo_and_redo(world: World, scene: Scene) -> None:
    moved(world.ann, scene.chart, "sheet")
    undo(world.ann)
    eventually(lambda: _assert("Slide 1" in tab_names(world.ann), "the slide is back"))
    world.ann.menu("Edit", "Redo")
    eventually(lambda: _assert("Slide 1" not in tab_names(world.ann), "the slide is gone again"))


@then(parsers.parse('the history shows one entry more, "{words}"'))
def _history(world: World, scene: Scene, words: str) -> None:
    assert words == MOVED
    eventually(lambda: _equal(sorted(history(world.ann)), sorted([*scene.entries, MOVED])))


@given("I referenced the chart in the chat")
def _referenced(world: World, scene: Scene) -> None:
    ann = world.ann
    where = shown_chart(ann, scene.chart)
    ann.page.locator(where).click()
    ann.page.wait_for_selector(f"{where}.selected")
    _equal(reference_in_chat(ann), f"#{scene.chart}")


@when("I follow the reference")
def _follow(world: World, scene: Scene) -> None:
    moved(world.ann, scene.chart, "sheet")
    leave_chat(world.ann)
    world.ann.page.locator(REFERENCES).last.click()


@then("Sheet1 is shown and the chart is pointed at")
def _pointed(world: World, scene: Scene) -> None:
    obj, _ = object_called(world.ann, scene.chart)
    world.ann.page.wait_for_selector(f"[data-object={obj['id']}].pointed")
    _equal(shown_tab(world.ann), ("sheet", "Sheet1"))


@when("I load the page again")
def _load_again(world: World, scene: Scene) -> None:
    moved(world.ann, scene.chart, "sheet")
    world.ann.reopen()


# ------------------------------------------------------------------------------------------------ colleagues
def joins(world: World, name: str, role: str) -> None:
    person = world.join(name)
    world.ann.share(person, role)
    person.open()
    person.wait_until_open()


@given("Ben, an editor, has the document open")
def _ben(world: World) -> None:
    joins(world, "Ben", "editor")


@given("Vera, a viewer, has the document open")
def _vera(world: World) -> None:
    joins(world, "Vera", "viewer")


@when("Vera opens the object menu of the chart")
def _vera_menu(world: World, scene: Scene) -> None:
    vera = world.people["Vera"]
    open_menu_of(vera, shown_chart(vera, scene.chart))


@then(parsers.parse('it holds only the greyed line "{line}"'))
def _one_line(world: World, line: str) -> None:
    page = world.people["Vera"].page
    entries = page.locator(f"{OBJECT_MENU} [role^=menuitem]")
    _equal([t.strip() for t in entries.all_inner_texts()], [line])
    assert entries.first.is_disabled()


@given('Ben has the slide "Slide 1" shown')
def _ben_on_slide(world: World) -> None:
    on_tab(world.people["Ben"], "Slide 1")


@then('Ben\'s tabs read "Sheet1", and Sheet1 is shown to him with the chart')
def _ben_sees(world: World, scene: Scene) -> None:
    ben = world.people["Ben"]
    eventually(lambda: _equal(tab_names(ben), ["Sheet1"]))
    eventually(lambda: _equal(shown_tab(ben), ("sheet", "Sheet1")))
    has_corner_at(ben, scene.chart, "Sheet1", "D1")


@given('there is a second sheet "Costs", and Ben has it shown')
def _ben_on_costs(world: World) -> None:
    add_sheet(world.ann, "Costs")
    tab_called(world.people["Ben"], "Costs").wait_for()
    on_tab(world.people["Ben"], "Costs")


@then('"Costs" is still shown to Ben')
def _ben_stays(world: World) -> None:
    ben = world.people["Ben"]
    eventually(lambda: _equal(tab_names(ben), ["Sheet1", "Costs"]))
    _equal(shown_tab(ben), ("sheet", "Costs"))


@given("Ben has selected the chart")
def _ben_selects(world: World, scene: Scene) -> None:
    ben = world.people["Ben"]
    where = shown_chart(ben, scene.chart)
    ben.page.locator(where).click()
    ben.page.wait_for_selector(f"{where}.selected")
    world.ann.page.locator("[data-testid=other-on-object][data-user=ben]").wait_for()


@then("I am told that Ben holds it, and the chart is still on the slide")
def _held(world: World, scene: Scene) -> None:
    has_notice(world.ann, "ben is working there")
    _, tab = object_called(world.ann, scene.chart)
    _equal((tab["name"], shown_tab(world.ann)), ("Slide 1", ("slide", "Slide 1")))


@when("Ben drags the chart to F10 and lets it go")
def _ben_drags(world: World, scene: Scene) -> None:
    moved(world.ann, scene.chart, "sheet")
    world.ann.page.keyboard.press("Escape")  # I let go of it: what I have selected I hold
    ben = world.people["Ben"]
    where = has_corner_at(ben, scene.chart, "Sheet1", "D1")
    eventually(lambda: _equal(ben.page.locator("[data-testid=other-on-object]").count(), 0))
    drag(ben, where, 2 * 96, 9 * 26)
    has_corner_at(ben, scene.chart, "Sheet1", "F10")
    ben.page.keyboard.press("Escape")


@then("I am told that Ben changed it after me, and the chart is at F10")
def _changed_after(world: World, scene: Scene) -> None:
    has_notice(world.ann, "ben changed this after you")
    has_corner_at(world.ann, scene.chart, "Sheet1", "F10")


@when('Ben inserts a chart "Other" as a slide, which is called "Slide 1"')
def _ben_inserts(world: World, scene: Scene) -> None:
    ben = world.people["Ben"]
    moved(world.ann, scene.chart, "sheet")
    eventually(lambda: _equal(tab_names(ben), ["Sheet1"]))
    insert_as_slide(ben, "Other", "A1:B4", None)
    eventually(lambda: _equal(tab_names(world.ann), ["Sheet1", "Slide 1"]))


@then('I am told that there is already a slide called "Slide 1", and the chart is still on Sheet1')
def _name_taken(world: World, scene: Scene) -> None:
    has_notice(world.ann, "There is already a slide called “Slide 1”")
    has_corner_at(world.ann, scene.chart, "Sheet1", "D1")


@when('Ben deletes the text box "Note", and "Slide 1" goes')
def _ben_empties(world: World, scene: Scene) -> None:
    ben = world.people["Ben"]
    moved(world.ann, scene.chart, "sheet")
    on_tab(ben, "Slide 1")
    ben.page.locator(f"{SLIDE} .obj.text", has_text="Note").click()
    ben.page.wait_for_selector(f"{SLIDE} .obj.text.selected")
    ben.page.keyboard.press("Delete")
    eventually(lambda: _equal(tab_names(world.ann), ["Sheet1"]))


@then("I am told in words that the slide is gone, and the chart is still on Sheet1")
def _slide_gone(world: World, scene: Scene) -> None:
    has_notice(world.ann, "can no longer be undone", "the slide it was on is gone")
    has_corner_at(world.ann, scene.chart, "Sheet1", "D1")
