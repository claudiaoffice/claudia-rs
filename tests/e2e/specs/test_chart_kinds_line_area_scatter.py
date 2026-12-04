"""Line, area and scatter charts: the steps of ``specs/computes/chart-kinds-line-area-scatter.feature``
(E6.33 slice B, D1880 to D1885).

What a person does in the panel is done on the page. "I insert a … chart of …" opens the panel on the table and
chooses the kind: what is checked is its preview, which is the chart that is inserted (D1863; the conformance suite
``test_chart_kinds.py`` holds every kind to that). A chart a scenario starts from is put there through the document's
own connection. The scenarios that need no page carry the tag of the unit or file test that checks them."""

from __future__ import annotations

import re

import pytest
from chart_world import PREVIEW, ask, choose_only, first_sheet, insert, open_on_table, panel, same, table, write
from conftest import World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import CHART_ON_SHEET

scenarios("../../../claudiaoffice-log/specs/computes/chart-kinds-line-area-scatter.feature")

KINDS = {"line": "Line", "area": "Area", "scatter": "Scatter", "bar": "Bar"}


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


def names_in(words: str) -> list[str]:
    """The names of a list in a sentence: "Amount and Costs", "East, West and North"."""
    return re.split(r",? and |, ", words)


def drawn(world: World, where: str = PREVIEW) -> dict:
    """What Plotly was given to draw: the traces and the layout."""
    world.ann.page.wait_for_selector(f"{where} .js-plotly-plot", state="attached")
    return world.ann.page.eval_on_selector(
        f"{where} .js-plotly-plot", "el => JSON.parse(JSON.stringify({data: el.data, layout: el.layout}))"
    )


def traces(world: World, name: str | None = None, where: str = PREVIEW) -> list[dict]:
    return [one for one in drawn(world, where)["data"] if name is None or one["name"] == name]


def choose_kind(world: World, name: str) -> None:
    panel(world.ann).get_by_role("radio", name=name, exact=True).check()
    eventually(lambda: same(drawn(world)["data"][0]["type"] if drawn(world)["data"] else None, _type_of(name)))


def _type_of(name: str) -> str:
    return "bar" if name == "Bar" else "scatter"


def option(world: World, name: str):
    return panel(world.ann).get_by_label(name, exact=True)


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region", "Manager", "Amount" and "Costs" in A1 to D1')
def _headers(world: World) -> None:
    write(world.ann, {"A1": "Region", "B1": "Manager", "C1": "Amount", "D1": "Costs"})


@given("below them East, Kim, 300, 200; West, Lee, 120, 90; and North, Kim, 70, 60")
def _rows(world: World) -> None:
    rows = {
        "A": ("East", "West", "North"),
        "B": ("Kim", "Lee", "Kim"),
        "C": ("300", "120", "70"),
        "D": ("200", "90", "60"),
    }
    write(world.ann, {f"{c}{r}": v for c, values in rows.items() for r, v in enumerate(values, start=2)})


@given(parsers.re(r'(?P<cells>[A-Z]\d+:[A-Z]\d+) is the table "(?P<name>\w+)"$'))
def _table(world: World, cells: str, name: str) -> None:
    table(world.ann, name, cells)


@given('F1:H5 is the table "Monthly" with Month, East and West')
def _monthly_headers(world: World) -> None:
    write(world.ann, {"F1": "Month", "G1": "East", "H1": "West"})


@given("below them Jan 300 100; Feb 120 200; Mar, nothing, 180; and Apr 90 150")
def _monthly(world: World) -> None:
    rows = [("Jan", "300", "100"), ("Feb", "120", "200"), ("Mar", "", "180"), ("Apr", "90", "150")]
    write(
        world.ann, {f"{c}{r}": v for r, row in enumerate(rows, start=2) for c, v in zip("FGH", row, strict=True) if v}
    )
    table(world.ann, "Monthly", "F1:H5")


@given(parsers.parse("G4 is {value:d}"))
def _g4(world: World, value: int) -> None:
    write(world.ann, {"G4": str(value)})


# ------------------------------------------------------------------------------------------------ the panel
@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)"$'))
def _open(world: World, name: str) -> None:
    open_on_table(world.ann, name)


@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)" and choose "(?P<kind>\w+)"$'))
def _open_and_choose(world: World, name: str, kind: str) -> None:
    open_on_table(world.ann, name)
    choose_kind(world, kind)


@given(parsers.re(r'the chart panel is open on "(?P<name>\w+)" with only (?P<value>\w+) for Value$'))
def _open_with(world: World, name: str, value: str) -> None:
    open_on_table(world.ann, name)
    choose_only(world.ann, "Value", value)


@given(
    parsers.re(
        r'the chart panel is open on "(?P<name>\w+)"(?: with only (?P<value>\w+) for Value and| with)'
        r' the kind "(?P<kind>\w+)"(?: and "(?P<off>[\w ]+)" off)?$'
    )
)
def _open_on_kind(world: World, name: str, value: str | None, kind: str, off: str | None) -> None:
    open_on_table(world.ann, name)
    if value:
        choose_only(world.ann, "Value", value)
    choose_kind(world, kind)
    if off:
        option(world, off).uncheck()


@when(parsers.parse('I choose "{kind}"'))
def _choose(world: World, kind: str) -> None:
    choose_kind(world, kind)


@when(parsers.re(r'I (?P<way>tick|untick) "(?P<name>[\w ]+)"$'))
def _tick(world: World, way: str, name: str) -> None:
    box = option(world, name)
    box.check() if way == "tick" else box.uncheck()


@then(parsers.parse('the kinds show "{kind}" under "{purpose}"'))
@then(parsers.parse('"{kind}" under "{purpose}"'))
def _kind_under(world: World, kind: str, purpose: str) -> None:
    group = panel(world.ann).locator("fieldset.kinds", has=world.ann.page.locator("legend", has_text=purpose))
    group.get_by_role("radio", name=kind, exact=True).wait_for()


@then(parsers.parse('"{one}" and "{other}" under "{purpose}"'))
def _two_under(world: World, one: str, other: str, purpose: str) -> None:
    _kind_under(world, one, purpose)
    _kind_under(world, other, purpose)


@then(parsers.re(r"the preview has one line, (?P<name>\w+), over (?P<over>.+)$"))
def _one_line(world: World, name: str, over: str) -> None:
    def there() -> None:
        (line,) = traces(world)
        same(
            (line["name"], line["mode"].startswith("lines"), [str(x) for x in line["x"]]), (name, True, names_in(over))
        )

    eventually(there)


@then(parsers.parse("the options are {options}"))
def _options(world: World, options: str) -> None:
    wanted = [re.fullmatch(r"(.+) \((on|off)\)", one.strip()) for one in options.split(", ")]

    def there() -> None:
        boxes = panel(world.ann).locator("[data-testid^=chart-option-]")
        shown = [(box.evaluate("el => el.parentElement.textContent.trim()"), box.is_checked()) for box in boxes.all()]
        same(shown, [(found[1], found[2] == "on") for found in wanted if found])

    eventually(there)


@then(parsers.parse('"{name}" is off'))
def _is_off(world: World, name: str) -> None:
    eventually(lambda: same(option(world, name).is_checked(), False))


@then(parsers.parse('the panel says "{words}"'))
def _panel_says(world: World, words: str) -> None:
    panel(world.ann).get_by_text(words, exact=True).wait_for()


# ------------------------------------------------------------------------------------------------ inserting
@when(parsers.re(r'I insert an? (?P<kind>line|area|scatter) chart of "(?P<name>\w+)"$'))
def _insert(world: World, kind: str, name: str) -> None:
    open_on_table(world.ann, name)
    choose_kind(world, KINDS[kind])


@given(parsers.re(r'I inserted an? (?P<kind>line|area|scatter) chart of "(?P<name>\w+)"$'))
def _inserted(world: World, kind: str, name: str) -> None:
    insert(world.ann, table=name, kind=kind)


# ------------------------------------------------------------------------------------------------ lines
@then("the line East goes from Jan to Feb, stops, and goes on at Apr")
def _east_gap(world: World) -> None:
    def there() -> None:
        (east,) = traces(world, "East")
        same(
            ([str(x) for x in east["x"]], east["y"], east.get("connectgaps")),
            (["Jan", "Feb", "Mar", "Apr"], [300, 120, None, 90], False),
        )

    eventually(there)


@then("no point of East is at 0")
def _never_zero(world: World) -> None:
    (east,) = traces(world, "East")
    assert 0 not in east["y"], east["y"]


@then("every value of East and West has a dot")
def _dots(world: World) -> None:
    def there() -> None:
        lines = traces(world)
        same(
            [(one["name"], "markers" in one["mode"], one.get("marker", {}).get("size")) for one in lines],
            [("East", True, 6), ("West", True, 6)],
        )

    eventually(there)


def ends(world: World) -> dict[str, tuple]:
    return {note["hovertext"]: (str(note["x"]), note["text"]) for note in drawn(world)["layout"].get("annotations", [])}


@then(parsers.re(r'"East" is written beside the end of East at Apr, and "West" beside the end of West at Apr$'))
def _named_ends(world: World) -> None:
    eventually(lambda: same(ends(world), {"East": ("Apr", "East"), "West": ("Apr", "West")}))
    world.ann.page.locator(f"{PREVIEW} .annotation-text", has_text="West").wait_for()


@then("the chart has no legend")
def _no_legend(world: World) -> None:
    eventually(lambda: same(drawn(world)["layout"]["showlegend"], False))
    assert world.ann.page.locator(f"{PREVIEW} .legend").count() == 0


@then("nothing is written at the end of the line")
def _no_end(world: World) -> None:
    eventually(lambda: same((len(traces(world)), ends(world)), (1, {})))


@then("the legend names East and West")
def _legend(world: World) -> None:
    eventually(lambda: same(world.ann.page.locator(f"{PREVIEW} .legendtext").all_text_contents(), ["East", "West"]))
    same(ends(world), {})


# ------------------------------------------------------------------------------------------------ areas
@then("the area of West lies on top of East")
def _on_top(world: World) -> None:
    eventually(
        lambda: same(
            [(one["name"], one.get("stackgroup")) for one in traces(world)], [("East", "one"), ("West", "one")]
        )
    )


@then(parsers.parse("the top edge is at {tops}"))
def _tops(world: World, tops: str) -> None:
    def there() -> None:
        sums = [sum(values) for values in zip(*(one["y"] for one in traces(world)), strict=True)]
        same(sums, [float(top) for top in names_in(tops)])

    eventually(there)


@then("the area of East can be seen behind West")
def _see_through(world: World) -> None:
    def there() -> None:
        fills = {one["name"]: one.get("fillcolor", "") for one in traces(world)}
        alphas = [float(re.fullmatch(r"rgba\(\d+,\d+,\d+,([\d.]+)\)", fill)[1]) for fill in fills.values()]  # type: ignore[index]
        assert all(alpha < 1 for alpha in alphas) and all("stackgroup" not in one for one in traces(world)), fills

    eventually(there)


# ------------------------------------------------------------------------------------------------ scatter
def points(world: World, name: str) -> list[tuple[float, float]]:
    (one,) = traces(world, name)
    return list(zip(one["x"], one["y"], strict=True))


@then(parsers.re(r"the preview has the points (?P<said>.+) of the series (?P<name>\w+)$"))
def _points(world: World, said: str, name: str) -> None:
    wanted = [(float(x), float(y)) for x, y in re.findall(r"\((\d+), (\d+)\)", said)]
    eventually(lambda: same(points(world, name), wanted))


@then(parsers.parse('the axes are titled "{x}" and "{y}"'))
def _titled(world: World, x: str, y: str) -> None:
    layout = drawn(world)["layout"]
    same((layout["xaxis"]["title"]["text"], layout["yaxis"]["title"]["text"]), (x, y))


@then("X offers Amount and Costs, and not Region or Manager")
def _x_offers(world: World) -> None:
    field = panel(world.ann).locator("[data-testid=chart-channel-x]")

    def there() -> None:
        listed = [text.strip() for text in field.locator("option").all_inner_texts()]
        same(listed[1:], ["Amount", "Costs"])

    eventually(there)


@then(parsers.re(r"a line goes from (?P<said>.+)$"))
def _joined(world: World, said: str) -> None:
    wanted = [(float(x), float(y)) for x, y in re.findall(r"\((\d+), (\d+)\)", said)]

    def there() -> None:
        (costs,) = traces(world, "Costs")
        same((costs["mode"], points(world, "Costs")), ("lines+markers", wanted))

    eventually(there)


@then("the chart has gridlines across and up")
def _grid(world: World) -> None:
    def there() -> None:
        layout = drawn(world)["layout"]
        same((layout["xaxis"]["showgrid"], layout["yaxis"]["showgrid"]), (True, True))

    eventually(there)
    assert world.ann.page.locator(f"{PREVIEW} .xgrid").count() > 0
    assert world.ann.page.locator(f"{PREVIEW} .ygrid").count() > 0


# ------------------------------------------------------------------------------------------------ printing
@when("I open the print preview")
def _print_preview(world: World) -> None:
    world.seen = world.ann.page.eval_on_selector(
        f"{CHART_ON_SHEET} .js-plotly-plot",
        "el => [...el.querySelectorAll('.main-svg')].map(s => s.outerHTML).join('')",
    )
    world.ann.menu("File", "Print…")
    world.ann.page.wait_for_selector("[data-testid=print-preview]")
    world.ann.page.wait_for_selector("[data-testid=print-print]:not([disabled])", timeout=30000)


@then("the chart on the page shows what the chart on the sheet shows")
def _printed(world: World) -> None:
    """The layout library draws the chart's picture on the page as its own shapes and words: each word of the chart on
    the sheet (its names at the ends of lines or its legend, its axis titles and labels) is on the page."""
    words = re.findall(r'class="(?:legendtext|annotation-text|xtitle|ytitle)"[^>]*>([^<]+)<', world.seen)
    words += re.findall(r'class="(?:xtick|ytick)"[^>]*>.*?<text[^>]*>([^<]+)<', world.seen)
    on_page = world.ann.page.eval_on_selector_all(
        "[data-testid=print-pages] .page svg text", "els => els.map(e => e.textContent.trim())"
    )
    assert words, world.seen
    missing = sorted({word for word in words if word not in on_page})
    assert not missing, (missing, on_page)


# ------------------------------------------------------------------------------------------------ same colour
@given("G1 and H1 have two styles a person added, each with a light green background")
def _green(world: World) -> None:
    sheet = first_sheet(world.ann)
    for col in (6, 7):
        target = {"sheet": sheet, "range": [0, col, 0, col]}
        ask(world.ann, "deviate", parent="body-text", targets=[target], set={"background-color": "#c8e6c9"})


@then("West is dashed and East is not")
def _dashed(world: World) -> None:
    def there() -> None:
        dashes = {one["name"]: one.get("line", {}).get("dash") for one in traces(world)}
        same((dashes["East"] in (None, "solid"), dashes["West"] not in (None, "solid")), (True, True))

    eventually(there)


@then("the panel says that East and West have the same colour")
def _same_colour(world: World) -> None:
    panel(world.ann).get_by_text(re.compile("same colour")).wait_for(timeout=5000)
