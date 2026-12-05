"""Charts in computes: the steps of ``claudiaoffice-log/specs/computes/charts.feature`` (E6.33, D1863, D1865), and the
part of the conformance suite of the catalogue of chart kinds (D1866) that needs a browser: Plotly accepts and prints
every kind's figure.

What a chart draws is read off Plotly's own drawing (``el.data``), in the panel's preview and on the slide."""

from __future__ import annotations

import re
from pathlib import Path

import pytest
from conftest import Person, World, eventually
from fonts_world import connected
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import CHART_ON_SLIDE, go_to, tab_names, type_cells

scenarios("../../../claudiaoffice-log/specs/computes/charts.feature")

PANEL = "[data-testid=chart-panel]"
PREVIEW = "[data-testid=chart-preview]"
PLOT = ".js-plotly-plot"
INSERT = f"{PANEL} button[type=submit]"
ROOT = Path(__file__).resolve().parents[3]
PLOTLY = ROOT / "web" / "node_modules" / "plotly.js-dist-min" / "plotly.min.js"
A_PHONE = {"width": 390, "height": 800}
MOST_TABS = 40  # the panel has fewer places for the focus than this


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


def panel(person: Person):
    return person.page.locator(PANEL)


def open_panel(person: Person) -> None:
    person.menu("Insert", "Chart…")
    panel(person).wait_for()


def drawn(person: Person, where: str) -> list[tuple[str, float]]:
    """The bars of the first series: their categories and heights."""
    data = person.page.eval_on_selector(f"{where} {PLOT}", "el => [el.data[0]?.x ?? [], el.data[0]?.y ?? []]")
    return list(zip(*data, strict=True))


def preview_is(person: Person, bars: list[tuple[str, float]]) -> None:
    person.page.wait_for_selector(f"{PREVIEW}[data-shows=figure] {PLOT}")

    def same() -> None:
        assert drawn(person, PREVIEW) == bars

    eventually(same)


SALES = [("East", 300), ("West", 120), ("North", 70)]


@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region" and "Amount" in A1 and B1, and East 300, West 120 and North 70 below them')
def _sales(world: World) -> None:
    type_cells(world.ann, {"A1": "Region", "B1": "Amount", "A2": "East", "B2": "300", "A3": "West", "B3": "120"})
    type_cells(world.ann, {"A4": "North", "B4": "70"})
    world.ann.page.locator(".cell", has_text=re.compile("^70$")).wait_for(timeout=5000)


# -- opening ------------------------------------------------------------------------------------------------------
@when("I select A1:B4 and choose Insert ▸ Chart…")
@given("the panel is open on A1:B4")
def _open_on_cells(world: World) -> None:
    go_to(world.ann, "A1:B4")
    open_panel(world.ann)
    preview_is(world.ann, SALES)


@given(parsers.parse('the panel is open on A1:B4 and I typed the title "{title}"'))
@when(parsers.parse('I select A1:B4, choose Insert ▸ Chart… and type the title "{title}"'))
def _open_and_title(world: World, title: str) -> None:
    _open_on_cells(world)
    _title(world, title)


@when("I choose Insert ▸ Chart…")
def _choose(world: World) -> None:
    world.ann.page.keyboard.press("Control+Alt+c")  # (its key: a narrow window has the menus folded away)
    panel(world.ann).wait_for()


@when(parsers.parse('I type the title "{title}"'))
def _title(world: World, title: str) -> None:
    panel(world.ann).get_by_label("Title (optional)").fill(title)
    world.ann.page.wait_for_function(
        "([where, title]) => document.querySelector(where)?.layout?.title?.text === title",
        arg=[f"{PREVIEW} {PLOT}", title],
    )


@when("I insert the chart")
def _insert(world: World) -> None:
    world.seen = drawn(world.ann, PREVIEW), _layout(world.ann, PREVIEW)
    world.ann.page.click(f"{INSERT}:enabled")


def _layout(person: Person, where: str) -> dict:
    return person.page.eval_on_selector(
        f"{where} {PLOT}",
        "el => ({title: el.layout.title.text, x: el.layout.xaxis.title.text, y: el.layout.yaxis.title.text})",
    )


@then("the chart panel is open and the sheet can still be edited")
def _editable(world: World) -> None:
    ann = world.ann
    type_cells(ann, {"D1": "note"})
    ann.page.locator(".cell", has_text=re.compile("^note$")).wait_for()
    assert panel(ann).is_visible()


@then("the preview shows bars for East 300, West 120 and North 70")
@then("the preview still shows three bars")
def _three_bars(world: World) -> None:
    preview_is(world.ann, SALES)


@then("the history has no entry for a chart")
def _no_entry(world: World) -> None:
    assert not [e for e in world.ann.page.locator("ol.log > li.entry").all_inner_texts() if "chart" in e.lower()]


@then("the panel is closed")
@then("the chart panel is closed")
def _closed(world: World) -> None:
    panel(world.ann).wait_for(state="detached")


@then("the chart shows what the preview showed")
def _same_chart(world: World) -> None:
    ann = world.ann
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")
    assert (drawn(ann, CHART_ON_SLIDE), _layout(ann, CHART_ON_SLIDE)) == world.seen
    assert world.seen[1]["title"] == "Sales by region"


# -- the cells, the source ----------------------------------------------------------------------------------------
@when(parsers.parse("I change {cell} to {value}"))
def _change(world: World, cell: str, value: str) -> None:
    type_cells(world.ann, {cell: value})


@then(parsers.parse("the bar of East in the preview is {height:d} high"))
def _east(world: World, height: int) -> None:
    preview_is(world.ann, [("East", height), *SALES[1:]])


@when("I select A1:B2")
def _select_less(world: World) -> None:
    go_to(world.ann, "A1:B2")


@when('I select A1:B2 and choose "Use selection"')
def _use_selection(world: World) -> None:
    go_to(world.ann, "A1:B2")
    panel(world.ann).get_by_role("button", name="Use selection").click()


@then("the preview shows one bar")
def _one_bar(world: World) -> None:
    preview_is(world.ann, SALES[:1])


def define_table(person: Person, name: str = "Sales") -> None:
    go_to(person, "A1:B4")
    box = person.page.locator(".formulaRow input.name")
    box.fill(name)
    box.press("Enter")
    form = person.page.locator("[data-testid=name-define]")
    form.get_by_role("checkbox", name="First row is a header").check()
    form.get_by_role("checkbox", name="Grows with its last row").check()
    form.locator("button[type=submit]").click()
    form.wait_for(state="detached")


@given('A1:B4 is the table "Sales", which grows')
def _table(world: World) -> None:
    define_table(world.ann)


@given('the panel is open on "Sales"')
def _open_on_table(world: World) -> None:
    _open_on_cells(world)
    shown = panel(world.ann).get_by_label("Source").evaluate("el => el.selectedOptions[0].textContent.trim()")
    assert shown.startswith("Sales (")


@given('A1:B4 is the table "Sales" and the panel is open on it')
def _table_and_panel(world: World) -> None:
    ann = world.ann
    define_table(ann)
    ben = world.join("Ben")
    ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()
    _open_on_table(world)


@when("I type South and 90 in the row below the table")
def _grow(world: World) -> None:
    type_cells(world.ann, {"A5": "South", "B5": "90"})


@then("the preview shows a bar for South")
def _south(world: World) -> None:
    preview_is(world.ann, [*SALES, ("South", 90)])


@when('Ben deletes the name "Sales"')
def _ben_deletes(world: World) -> None:
    ben = world.people["Ben"]
    ben.menu("Tools", "Names…")
    row = ben.page.locator("[data-testid=names-dialog] tr[data-name=Sales]")
    row.get_by_role("button", name="Delete").click()
    row.get_by_role("button", name="Take away").click()


@then('the panel says that "Sales" is gone')
def _gone(world: World) -> None:
    panel(world.ann).get_by_role("alert").get_by_text("“Sales” is gone").wait_for()


@then("I cannot insert the chart")
def _cannot(world: World) -> None:
    assert world.ann.page.locator(INSERT).is_disabled()


@given("a slide is shown and the workbook has no table and no query result")
def _on_a_slide(world: World) -> None:
    _open_on_cells(world)
    world.ann.page.click(f"{INSERT}:enabled")
    world.ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")


@then('the preview shows a bar chart marked "Sample data"')
def _sample(world: World) -> None:
    ann = world.ann
    ann.page.wait_for_selector(f"{PREVIEW}[data-shows=sample] {PLOT}")
    assert ann.page.locator(PREVIEW).get_by_text("Sample data").is_visible()
    assert ann.page.eval_on_selector(f"{PREVIEW} {PLOT}", "el => el.data[0].type") == "bar"


# -- the keyboard, what the panel offers, other panels ------------------------------------------------------------
@when("I press Esc")
def _escape(world: World) -> None:
    world.ann.page.keyboard.press("Escape")


@then("the panel is closed and the workbook has no chart")
def _nothing_made(world: World) -> None:
    _closed(world)
    assert tab_names(world.ann) == ["Sheet1"]
    assert world.ann.page.locator(".viewport .object[data-object]").count() == 0


@then("when I choose Insert ▸ Chart… again the title is empty")
def _empty_title(world: World) -> None:
    open_panel(world.ann)
    assert panel(world.ann).get_by_label("Title (optional)").input_value() == ""


@when("I select A1:B4 and insert a chart using the keyboard alone")
def _by_keyboard(world: World) -> None:
    ann = world.ann
    go_to(ann, "A1:B4")
    ann.page.keyboard.press("Control+Alt+c")
    preview_is(ann, SALES)
    for _ in range(MOST_TABS):
        if ann.page.evaluate("where => document.activeElement === document.querySelector(where)", INSERT):
            break
        ann.page.keyboard.press("Tab")
    ann.page.keyboard.press("Enter")


@then("the workbook has a chart")
def _has_chart(world: World) -> None:
    world.ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")


@then(parsers.parse('the kinds show "{kind}" under "{purpose}", and no kind that is not built yet'))
def _kinds(world: World, kind: str, purpose: str) -> None:
    group = panel(world.ann).get_by_role("group", name=purpose)
    assert kind in [t.strip() for t in group.locator(".kind").all_inner_texts()]
    built = [
        one["name"] for one in connected(world.ann, ("chart_kinds", {}))[0]
    ]  # (the catalogue has only what is built)
    assert [t.strip() for t in panel(world.ann).locator(".kind").all_inner_texts()] == built


@then('the channels Category and Value are "Automatic"')
def _channels(world: World) -> None:
    for channel in ("category", "value"):
        field = panel(world.ann).locator(f"[data-testid=chart-channel-{channel}]")
        assert (field.locator("option").first if channel == "category" else field).inner_text().startswith("Automatic")


@then("the options include Gridlines")
def _gridlines(world: World) -> None:
    assert panel(world.ann).get_by_label("Gridlines").is_checked()


@when("I open Search & Replace")
def _search(world: World) -> None:
    world.ann.page.locator("[role=grid]").focus()
    world.ann.page.keyboard.press("Control+f")
    world.ann.page.wait_for_selector("[data-testid=search-panel]")


@then(parsers.parse('both panels are open and the title is still "{title}"'))
def _both(world: World, title: str) -> None:
    ann = world.ann
    assert panel(ann).get_by_label("Title (optional)").input_value() == title
    search, chart = ann.page.locator("[data-testid=search-panel]").bounding_box(), panel(ann).bounding_box()
    assert search and chart and chart["x"] + chart["width"] <= search["x"]


@given("a window as narrow as a phone")
def _narrow(world: World) -> None:
    go_to(world.ann, "A1:B4")
    world.ann.page.set_viewport_size(A_PHONE)


@then("the panel is at the bottom of the window and can be scrolled")
def _at_the_bottom(world: World) -> None:
    ann = world.ann
    preview_is(ann, SALES)
    box = panel(ann).bounding_box()
    assert box and box["y"] >= 0 and A_PHONE["height"] - 20 <= box["y"] + box["height"] <= A_PHONE["height"]
    assert ann.page.locator(INSERT).is_visible()
    assert ann.page.eval_on_selector(f"{PANEL} .body", "el => el.scrollHeight > el.clientHeight")


@given('I am a viewer of "sales"')
def _viewer(world: World) -> None:
    vera = world.join("Vera")
    world.ann.share(vera, "viewer")
    vera.open()
    vera.wait_until_open()


@then("Insert ▸ Chart… is not offered")
def _not_offered(world: World) -> None:
    vera = world.people["Vera"]
    insert = vera.page.locator('.menus .title:text-is("Insert")')
    if insert.count() and insert.is_visible():
        insert.click()
        assert vera.menu_item("Chart…").count() == 0 or vera.menu_item("Chart…").is_disabled()


@given("B3 holds a text and B4 an error")
def _odd_cells(world: World) -> None:
    type_cells(world.ann, {"B3": "n/a", "B4": "=1/0"})


@when("I insert a bar chart of A1:B4")
def _insert_a_chart(world: World) -> None:
    go_to(world.ann, "A1:B4")
    open_panel(world.ann)
    world.ann.page.click(f"{INSERT}:enabled")


@then("the chart is drawn, and the bars of West and North are 0 high")
def _zero(world: World) -> None:
    ann = world.ann
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")
    assert drawn(ann, CHART_ON_SLIDE) == [("East", 300), ("West", 0), ("North", 0)]


# -- the conformance suite: Plotly accepts every kind (D1866) -----------------------------------------------------
def test_plotly_accepts_the_figure_of_every_chart_kind(world: World) -> None:
    from claudia_computes.chart_kinds import CATALOGUE
    from claudia_computes.charts import sample_figure

    page = world.browser.new_page()  # (a page of its own: Claudia's lets no script in)
    page.add_script_tag(path=str(PLOTLY))
    for kind in CATALOGUE.values():
        figure = sample_figure(kind.id)
        assert page.evaluate("f => (Plotly.validate(f.data, f.layout) ?? []).map(p => p.msg)", figure) == [], kind.id
        size = {"width": 480, "height": 300, "format": "svg" if kind.print_as == "svg" else "png"}
        picture = page.evaluate("([f, size]) => Plotly.toImage(f, size)", [figure, size])
        assert picture.startswith("data:image/"), kind.id
    page.close()
