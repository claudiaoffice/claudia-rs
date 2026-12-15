"""Pie, histogram, box and heatmap charts: the steps of ``specs/computes/chart-kinds-pie-histogram-box-heatmap.feature``
(E6.33 #607, D1940 to D1944).

What a person does in the panel is done on the page: "I insert a … of …" opens the panel on the table and chooses the
kind, and what is checked is its preview, which is the chart that is inserted (D1863). The pictures an export carries
are drawn by this window (D1942): those scenarios export through File ▸ Manage ▸ Export… and look into the file. The
scenarios that need no page carry the tag of the unit or file test that checks them."""

from __future__ import annotations

import io
import re
import zipfile

import pytest
from chart_world import (
    PREVIEW,
    ask,
    channel_reads,
    choose,
    choose_only,
    first_sheet,
    kind_offered,
    name_called,
    open_on_table,
    panel,
    pick_kind,
    same,
    table,
    write,
)
from conftest import World, eventually
from PIL import Image
from pytest_bdd import given, parsers, scenarios, then, when
from test_chart_kinds_line_area_scatter import drawn, names_in, option, traces
from test_move_to_sheet import add_sheet
from test_names import export

from claudia_computes.testing import chart_definition

scenarios("../../../claudiaoffice-log/specs/computes/chart-kinds-pie-histogram-box-heatmap.feature")

KINDS = {"pie": "Pie", "histogram": "Histogram", "box": "Box", "heatmap": "Heatmap"}
#: The trace each kind draws in the preview, which tells that the kind was taken.
TRACES = {"Pie": "pie", "Histogram": "bar", "Box": "box", "Heatmap": "heatmap", "Bar": "bar"}


def choose_kind(world: World, name: str) -> None:
    pick_kind(world.ann, name)
    eventually(lambda: same(drawn(world)["data"][0]["type"] if drawn(world)["data"] else None, TRACES[name]))


#: The tables of the Background, each its cells; the rows of the next "below them" go under the last one.
TABLES = {"Visits": "A1:C9", "Share": "E1:G5", "Hours": "I1:L4"}


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "survey" in which I am Ann, an owner')
def _survey(world: World) -> None:
    world.join("Ann", app="computes").create()


@given(parsers.re(r'(?P<cells>[A-Z]\d+:[A-Z]\d+) is the table "(?P<name>\w+)" with (?P<headers>.+)$'))
def _headers(world: World, cells: str, name: str, headers: str) -> None:
    first = cells.split(":")[0]
    column, row = ord(first[0]), int(first[1:])
    write(world.ann, {f"{chr(column + n)}{row}": header for n, header in enumerate(names_in(headers))})
    world.last_table = (name, cells)  # type: ignore[attr-defined]


@given(parsers.re(r"below them (?P<rows>.+)$"))
def _rows(world: World, rows: str) -> None:
    name, cells = world.last_table  # type: ignore[attr-defined]
    first = cells.split(":")[0]
    column, row = ord(first[0]), int(first[1:]) + 1
    for offset, line in enumerate(re.split(r"; (?:and )?", rows)):
        words = line.replace(",", "").split()
        values = {
            f"{chr(column + n)}{row + offset}": ("" if word == "nothing" else word) for n, word in enumerate(words)
        }
        write(world.ann, {cell: value for cell, value in values.items() if value})
    table(world.ann, name, cells)


# ------------------------------------------------------------------------------------------------ the panel
@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)"$'))
def _open(world: World, name: str) -> None:
    open_on_table(world.ann, name)


@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)" and choose "(?P<kind>\w+)"$'))
def _open_and_choose(world: World, name: str, kind: str) -> None:
    open_on_table(world.ann, name)
    choose_kind(world, kind)


@then(parsers.parse('the kinds show "{kind}" under "{purpose}"'))
def _kind_under(world: World, kind: str, purpose: str) -> None:
    kind_offered(world.ann, kind, purpose)


@then(parsers.parse('"{one}" and "{other}" under "{purpose}"'))
def _two_under(world: World, one: str, other: str, purpose: str) -> None:
    _kind_under(world, one, purpose)
    _kind_under(world, other, purpose)


@then(parsers.parse('under the icons the panel says "{words}"'))
def _chosen(world: World, words: str) -> None:
    eventually(lambda: same(panel(world.ann).get_by_test_id("chart-kind-chosen").inner_text().strip(), words))


@then(parsers.parse('"{kind}" under "{purpose}", beside "{other}"'))
def _beside(world: World, kind: str, purpose: str, other: str) -> None:
    _kind_under(world, kind, purpose)
    _kind_under(world, other, purpose)


@then(parsers.parse("the options are {options}"))
def _options(world: World, options: str) -> None:
    wanted = [re.fullmatch(r"(.+) \((.+)\)", one.strip()) for one in options.split(", ")]

    def as_shown(box) -> tuple[str, str]:  # noqa: ANN001 (a locator)
        kind = box.evaluate("el => el.tagName.toLowerCase() + ':' + (el.type || '')")
        label = box.evaluate(
            "el => el.parentElement.firstChild.textContent.trim() || el.parentElement.textContent.trim()"
        )
        if kind == "input:checkbox":
            return label, "on" if box.is_checked() else "off"
        if kind == "input:number":
            return label, box.input_value() or "automatic"
        return label, box.evaluate("el => el.options[el.selectedIndex].text")

    def there() -> None:
        boxes = panel(world.ann).locator("[data-testid^=chart-option-]").all()
        same([as_shown(box) for box in boxes], [(found[1], found[2]) for found in wanted if found])

    eventually(there)


@given(parsers.parse('the chart panel is open on "{name}" with the kind "{kind}"'))
def _open_on_kind(world: World, name: str, kind: str) -> None:
    open_on_table(world.ann, name)
    choose_kind(world, kind)


@when(parsers.parse("I add {column} to Value"))
def _add(world: World, column: str) -> None:
    """The column the channel reads now (automatic: "Automatic (Sales)"), and ``column`` as well."""
    now = channel_reads(world.ann, "Value")
    shown = re.fullmatch(r".*\((.+)\)", now)
    choose_only(world.ann, "Value", *names_in(shown[1] if shown else now), column)


@then(parsers.parse('the panel says "{words}"'))
def _panel_says(world: World, words: str) -> None:
    """Said in the panel, or, for what keeps a chart from being drawn, in its preview, whose label has the whole
    sentence (the picture wraps it)."""
    preview = world.ann.page.locator(PREVIEW)

    def there() -> None:
        label = preview.get_attribute("aria-label") or ""
        same(words in label or panel(world.ann).get_by_text(words, exact=True).count() > 0, True)

    eventually(there)


@then('"Insert" is not available')
def _no_insert(world: World) -> None:
    eventually(lambda: same(panel(world.ann).locator("button[type=submit]").is_enabled(), False))


# ------------------------------------------------------------------------------------------------ inserting
def _insert(world: World, kind: str, name: str, value: str | None = None, group: str | None = None) -> None:
    open_on_table(world.ann, name)
    choose_kind(world, KINDS[kind])
    if value:
        choose_only(world.ann, "Value", value)
    if group:
        choose(world.ann, "Group", group)


@when(
    parsers.re(
        r'I insert an? (?P<kind>pie chart|histogram|heatmap) of "(?P<name>\w+)"(?: with (?P<value>\w+) for Value)?$'
    )
)
@given(parsers.re(r'an? (?P<kind>pie chart|histogram) of "(?P<name>\w+)"(?: with (?P<value>\w+) for Value)?$'))
def _insert_kind(world: World, kind: str, name: str, value: str | None) -> None:
    _insert(world, kind.removesuffix(" chart"), name, value)


@when(
    parsers.re(r'I insert a box chart of "(?P<name>\w+)" with (?P<value>\w+) for Value and (?P<group>\w+) for Group$')
)
def _insert_box(world: World, name: str, value: str, group: str) -> None:
    _insert(world, "box", name, value, group)


@when(parsers.parse('I set "{name}" to {value:d} in its panel'))
def _set(world: World, name: str, value: int) -> None:
    field = option(world, name)
    field.fill(str(value))
    field.press("Tab")


# -- pie
@then(parsers.re(r"the pie has the slices (?P<names>.+), clockwise from the top, in the order of the rows$"))
def _slices(world: World, names: str) -> None:
    def there() -> None:
        (pie,) = traces(world)
        same((pie["labels"], pie["direction"], pie["rotation"], pie["sort"]), (names_in(names), "clockwise", 0, False))

    eventually(there)


@then(parsers.parse("{name} is half of the pie"))
def _half(world: World, name: str) -> None:
    (pie,) = traces(world)
    same(pie["values"][pie["labels"].index(name)] * 2, sum(pie["values"]))


# -- histogram
@then("the bars stand side by side, with no gap between them")
def _touching(world: World) -> None:
    eventually(lambda: same((traces(world)[0]["type"], _drawn_layout(world)["bargap"]), ("bar", 0)))


@then("the axis shows the edges of the bins")
def _edges(world: World) -> None:
    ticks = _drawn_layout(world)["xaxis"]["tickvals"]
    (bars,) = traces(world)
    same(len(ticks), len(bars["y"]) + 1)


@then(parsers.parse("the bars count {count:d} values in all"))
def _count(world: World, count: int) -> None:
    eventually(lambda: same(sum(traces(world)[0]["y"]), count))


@then(parsers.re(r"the bins are (?P<bins>.+)$"))
def _bins(world: World, bins: str) -> None:
    edges = sorted({float(n) for n in re.findall(r"\d+", bins)})
    eventually(lambda: same([float(tick) for tick in _drawn_layout(world)["xaxis"]["tickvals"]], edges))


@then(parsers.re(r"they count (?P<counts>.+)$"))
def _counts(world: World, counts: str) -> None:
    eventually(lambda: same(traces(world)[0]["y"], [float(n) for n in names_in(counts)]))


# -- box
@then(parsers.re(r"there are three boxes, (?P<names>.+), in the order of the rows$"))
def _boxes(world: World, names: str) -> None:
    eventually(
        lambda: same([(one["type"], one["name"]) for one in traces(world)], [("box", n) for n in names_in(names)])
    )


@then("each shows the median, the quartiles and the whiskers")
def _box_parts(world: World) -> None:
    same(all(one["y"] and one["quartilemethod"] == "inclusive" for one in traces(world)), True)


# -- heatmap
@then(parsers.re(r"it has the rows (?P<rows>.+) and the columns (?P<columns>.+)$"))
def _grid(world: World, rows: str, columns: str) -> None:
    def there() -> None:
        (heat,) = traces(world)
        same((heat["y"], heat["x"]), (names_in(rows), names_in(columns)))

    eventually(there)


@then(parsers.parse("{high:d} is the darkest cell and {low:d} the lightest"))
def _darkest(world: World, high: int, low: int) -> None:
    (heat,) = traces(world)
    known = [value for row in heat["z"] for value in row if value is not None]
    light, dark = heat["colorscale"][0][1], heat["colorscale"][-1][1]
    same((max(known), min(known), _luminance(dark) < _luminance(light)), (high, low, True))


@then(parsers.parse("a colour bar beside it goes from {low:d} to {high:d}"))
def _colour_bar(world: World, low: int, high: int) -> None:
    (heat,) = traces(world)
    known = [value for row in heat["z"] for value in row if value is not None]
    same((bool(heat.get("colorbar")), min(known), max(known)), (True, low, high))


@then("each cell shows its value")
def _values(world: World) -> None:
    same(traces(world)[0]["texttemplate"], "%{z}")


def _drawn_layout(world: World) -> dict:
    return world.ann.page.eval_on_selector(f"{PREVIEW} .js-plotly-plot", "el => JSON.parse(JSON.stringify(el.layout))")


def _luminance(colour: str) -> float:
    red, green, blue = (int(colour[i : i + 2], 16) for i in (1, 3, 5))
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue


# ------------------------------------------------------------------------------------------------ pictures
def _heatmap(world: World, sheet: str, show_as: str = "sheet") -> None:
    definition = chart_definition("heatmap", named=name_called(world.ann, "Hours")["id"])
    if show_as == "slide":
        place = {"after": first_sheet(world.ann)}
    else:
        place = {"sheet": sheet, "row": 8, "col": 1, "w": 480, "h": 300}
    ask(world.ann, "insert_chart", definition=definition, show_as=show_as, place=place, name="Heatmap of hours")


@given(parsers.parse('a heatmap of "Hours" and the app in dark mode'))
def _dark(world: World) -> None:
    _heatmap(world, first_sheet(world.ann))
    world.ann.page.emulate_media(color_scheme="dark")


@given(parsers.parse('a heatmap of "Hours" on Sheet2, which this window has not shown'))
def _on_sheet2(world: World) -> None:
    add_sheet(world.ann, "Sheet2")
    tabs = ask(world.ann, "tabs")
    sheet = next(tab["id"] for tab in tabs if tab["name"] == "Sheet2")
    _heatmap(world, sheet)


@given(parsers.parse('a heatmap of "Hours" on a slide of the document'))
def _on_slide(world: World) -> None:
    _heatmap(world, "", show_as="slide")
    world.ann.page.locator("[role=tab]", has_text="Sheet1").first.click()


@when(parsers.parse("I export the document as {fmt}"))
def _export(world: World, fmt: str) -> None:
    world.exported = export(world.ann, fmt)  # type: ignore[attr-defined]


def _pictures(world: World) -> list[Image.Image]:
    with zipfile.ZipFile(io.BytesIO(world.exported)) as file:  # type: ignore[attr-defined]
        names = [name for name in file.namelist() if name.endswith(".png") and not name.startswith("Thumbnails/")]
        return [Image.open(io.BytesIO(file.read(name))).convert("RGB") for name in names]


@then("the file holds a PNG of the heatmap at twice its size on the screen")
def _png_twice(world: World) -> None:
    (picture,) = _pictures(world)
    same(picture.size, (960, 600))


@then("the PNG has the light colours")
def _light(world: World) -> None:
    (picture,) = _pictures(world)
    same(picture.getpixel((4, 4)), (255, 255, 255))  # (the page around the chart: white, not the dark mode's)


@then("the file holds its picture")
def _holds(world: World) -> None:
    same(len(_pictures(world)), 1)


@then("Sheet2 was not shown")
def _not_shown(world: World) -> None:
    selected = world.ann.page.locator("[role=tab][aria-selected=true]").first.inner_text().strip()
    same(selected != "Sheet2", True)
