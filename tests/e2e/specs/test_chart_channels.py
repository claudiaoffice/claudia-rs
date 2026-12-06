"""Channels of a chart: the steps of ``claudiaoffice-log/specs/computes/chart-channels.feature`` (E6.33, UX-118).

What a person does in the panel is done on the page; a chart a scenario starts from is put there through the document's
own connection, and so are inserted and deleted rows and columns. The scenarios that need no page carry the tag of the
unit or file test that checks them."""

from __future__ import annotations

import re

import pytest
from chart_world import (
    PLOT,
    PREVIEW,
    SUBMIT,
    ask,
    categories,
    channel,
    channel_reads,
    chart_place,
    choose,
    choose_only,
    column,
    columns_of,
    edit,
    figure,
    first_sheet,
    insert,
    insert_it,
    open_on,
    open_on_table,
    panel,
    panel_says,
    same,
    says,
    series,
    shows,
    span,
    table,
    write,
    write_rows,
)
from conftest import World, eventually
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import CHART_ON_SHEET, CHART_ON_SLIDE, OBJECT_MENU, go_to, pick_tab, type_cells

scenarios("../../../claudiaoffice-log/specs/computes/chart-channels.feature")

MOST_TABS = 40  # the panel has fewer places for the focus than this
QUERY = '=SQL("SELECT Region, SUM(Amount) AS Total, SUM(Costs) AS {spent} FROM Sales GROUP BY Region")'


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


def names_in(words: str) -> list[str]:
    """The names of a list in a sentence: "Amount and Costs", "East, West and North"."""
    return re.split(r",? and |, ", words)


def remember(world: World) -> None:
    """Note what the chart shows now."""
    world.seen = series(world.ann, CHART_ON_SHEET), categories(world.ann, CHART_ON_SHEET)


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region", "Manager", "Amount" and "Costs" in A1 to D1')
def _headers(world: World) -> None:
    write(world.ann, {"A1": "Region", "B1": "Manager", "C1": "Amount", "D1": "Costs"})


@given("below them East, Kim, 300, 200; West, Lee, 120, 90; and North, Kim, 70, 60")
def _rows(world: World) -> None:
    rows = [("East", "Kim", "300", "200"), ("West", "Lee", "120", "90"), ("North", "Kim", "70", "60")]
    write_rows(world.ann, "ABCD", rows)


@given(parsers.re(r'(?P<cells>[A-Z]\d+:[A-Z]\d+) is the table "(?P<name>\w+)"$'))
def _table(world: World, cells: str, name: str) -> None:
    table(world.ann, name, cells)


@given('F1:G3 is the table "People" with two columns of text')
def _people(world: World) -> None:
    write(world.ann, {"F1": "Name", "G1": "Town", "F2": "Ann", "G2": "Ulm", "F3": "Ben", "G3": "Bonn"})
    table(world.ann, "People", "F1:G3")


@given('the name "Sales" was removed')
def _no_name(world: World) -> None:
    ask(world.ann, "remove_name", name="Sales")


# ------------------------------------------------------------------------------------------------ the panel
@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)"$'))
@given(parsers.re(r'the chart panel is open on "(?P<name>\w+)"$'))
def _open(world: World, name: str) -> None:
    open_on_table(world.ann, name)


@given(parsers.parse('the chart panel is open on "{name}" and Value is only "{value}"'))
@when(parsers.re(r'I open the chart panel on "(?P<name>\w+)" with only (?P<value>\w+) for Value'))
def _open_with(world: World, name: str, value: str) -> None:
    open_on_table(world.ann, name)
    choose_only(world.ann, "Value", value)


@given('the chart panel is open on "Sales" with series in rows')
def _open_in_rows(world: World) -> None:
    open_on_table(world.ann, "Sales")
    panel(world.ann).get_by_role("radio", name="Rows").check()
    shows(world.ann, PREVIEW, ["East", "West", "North"])


@given("the chart panel is open on the cells Sheet1!A1:D4")
def _open_on_cells(world: World) -> None:
    open_on(world.ann, "A1:D4")
    shows(world.ann, PREVIEW, ["Amount", "Costs"])
    world.seen = series(world.ann), categories(world.ann)


@then(parsers.parse('{one} reads "{first}" and {other} reads "{second}"'))
def _both_read(world: World, one: str, first: str, other: str, second: str) -> None:
    eventually(lambda: same((channel_reads(world.ann, one), channel_reads(world.ann, other)), (first, second)))


@then(parsers.parse('"{name}" reads "{words}"'))
def _reads(world: World, name: str, words: str) -> None:
    eventually(lambda: same(channel_reads(world.ann, name), words))


@then(parsers.parse('the panel says "{words}"'))
def _panel_says(world: World, words: str) -> None:
    panel(world.ann).get_by_text(words, exact=True).wait_for()


@then("the panel says that Value needs a column of numbers")
def _needs_numbers(world: World) -> None:
    panel_says(world.ann, "“Value” needs a column of numbers")
    says(world.ann, PREVIEW, "needs a column of numbers")


@then("I cannot insert the chart")
def _cannot(world: World) -> None:
    assert world.ann.page.locator(SUBMIT).is_disabled()


@then(parsers.re(r"the preview has the series (?P<names>.+?)(?: over (?P<over>.+))?$"))
def _preview_series(world: World, names: str, over: str | None) -> None:
    shows(world.ann, PREVIEW, names_in(names), names_in(over) if over else None)


@then(parsers.re(r"the preview has one series, (?P<name>\w+)$"))
def _one_series(world: World, name: str) -> None:
    shows(world.ann, PREVIEW, [name])


@then("the categories of the preview are Kim, Lee and Kim")
def _managers(world: World) -> None:
    eventually(lambda: same(categories(world.ann), ["Kim", "Lee", "Kim"]))


@then("the first series of the preview is Amount")
def _first_series(world: World) -> None:
    shows(world.ann, PREVIEW, ["Amount", "Costs"])


# ------------------------------------------------------------------------------------------------ choosing
@when(parsers.parse('I choose "{column}" for Category'))
def _category(world: World, column: str) -> None:
    choose(world.ann, "Category", column)


@when(parsers.re(r'I choose only "(?P<column>\w+)" for Value$'))
def _only(world: World, column: str) -> None:
    choose_only(world.ann, "Value", column)


@when('I choose "Automatic" for Value')
def _automatic(world: World) -> None:
    columns_of(world.ann, "Value").get_by_label("Automatic").check()


@when('I add "Amount" to Value')
def _add(world: World) -> None:
    columns_of(world.ann, "Value").get_by_label("Amount", exact=True).check()


@then("Value offers Amount and Costs, and not Region or Manager")
def _offers(world: World) -> None:
    labels = columns_of(world.ann, "Value").locator("label").all_inner_texts()
    same([text.strip() for text in labels], ["Automatic", "Amount", "Costs"])


@when("I insert the chart and load the page again")
def _insert_and_reload(world: World) -> None:
    insert_it(world.ann)
    world.ann.reopen()


@then("the chart has one series, Costs")
@then("the chart shows Costs")
def _chart_costs(world: World) -> None:
    shows(world.ann, CHART_ON_SHEET, ["Costs"])


@when("I choose another source")
def _another_source(world: World) -> None:
    go_to(world.ann, "A1:D3")
    panel(world.ann).get_by_role("button", name="Use selection").click()


@when("I choose series in rows")
def _in_rows(world: World) -> None:
    panel(world.ann).get_by_role("radio", name="Rows").check()


@then('all channels are "Automatic"')
def _all_automatic(world: World) -> None:
    for name in ("Category", "Value"):
        eventually(lambda name=name: _starts(channel_reads(world.ann, name), "Automatic"))
    same(channel_reads(world.ann, "Split by"), "None")


def _starts(got: str, want: str) -> None:
    assert got.startswith(want), got


@when('I choose only "Costs" for Value using the keyboard alone')
def _by_keyboard(world: World) -> None:
    page = world.ann.page
    panel(world.ann).get_by_label("Source").focus()

    def tab_to(where: str) -> None:
        for _ in range(MOST_TABS):
            page.keyboard.press("Tab")
            if page.evaluate("where => document.activeElement?.matches(where)", where):
                return
        raise AssertionError(f"Tab never came to {where}")

    tab_to("[data-testid=chart-channel-value]")
    page.keyboard.press("Enter")
    for _ in range(3):  # Automatic, Amount, Costs
        tab_to("[data-testid=chart-columns-value] input")
    page.keyboard.press("Space")


# ------------------------------------------------------------------------------------------------ split by
@given('F1:H5 is the table "Long" with Month, Region and Amount')
def _long(world: World) -> None:
    write(world.ann, {"F1": "Month", "G1": "Region", "H1": "Amount"})


@given("below them Jan East 300; Jan West 120; Feb East 70; and Mar West 90")
def _long_rows(world: World) -> None:
    rows = [("Jan", "East", "300"), ("Jan", "West", "120"), ("Feb", "East", "70"), ("Mar", "West", "90")]
    write_rows(world.ann, "FGH", rows)
    table(world.ann, "Long", "F1:H5", grows=True)


@given('the chart panel is open on "Long" with Month for Category and Amount for Value')
def _long_panel(world: World) -> None:
    open_on_table(world.ann, "Long")
    choose(world.ann, "Category", "Month")
    choose_only(world.ann, "Value", "Amount")


@given('"Long" has a second column of numbers, "Costs"')
def _second_column(world: World) -> None:
    write(world.ann, {"I1": "Costs", "I2": "1", "I3": "2", "I4": "3", "I5": "4"})
    table(world.ann, "Long", "F1:I5", grows=True)
    columns_of(world.ann, "Value").get_by_label("Costs", exact=True).wait_for()


@given('Value is "Amount" and "Costs"')
def _two_values(world: World) -> None:
    choose_only(world.ann, "Value", "Amount", "Costs")


@given('"Long" has another row, Jan East 50')
def _another_row(world: World) -> None:
    write(world.ann, {"F6": "Jan", "G6": "East", "H6": "50"})


@when("I split by Region")
def _split(world: World) -> None:
    choose(world.ann, "Split by", "Region")
    shows(world.ann, PREVIEW, ["East", "West"])


@then(parsers.re(r"the bars of (?P<name>\w+) are (?P<heights>[\d, and]+) high"))
def _bars(world: World, name: str, heights: str) -> None:
    eventually(lambda: same(series(world.ann)[name], [int(n) for n in re.findall(r"\d+", heights)]))


@then('"Split by" is greyed and says that it needs one column for Value')
def _split_greyed(world: World) -> None:
    field = channel(world.ann, "Split by")
    eventually(lambda: same(field.is_disabled(), True))
    said = world.ann.page.locator(f"#{field.get_attribute('aria-describedby')}")
    same(said.inner_text().strip(), "Splitting needs one column for Value")


@then("Value takes one column only")
def _takes_one(world: World) -> None:
    opened = columns_of(world.ann, "Value")
    assert opened.get_by_text("One column only").is_visible()
    opened.get_by_label("Costs", exact=True).check()
    assert not opened.get_by_label("Amount", exact=True).is_checked()


@then("no bar is 350 high")
def _not_added(world: World) -> None:
    eventually(lambda: same(sorted(h for h in series(world.ann)["East"] if h), [50, 70, 300]))


@then("the panel says that rows share a Category, that a chart does not add up, and that a pivot table does")
def _shared(world: World) -> None:
    panel_says(world.ann, "Several rows share a category: a chart does not add them up, a pivot table does")


# ------------------------------------------------------------------------------------------------ what a channel means
@given(parsers.re(r'I inserted a chart of "Sales" with Manager for Category and only Amount for Value'))
def _chosen(world: World) -> None:
    ann = world.ann
    chosen = {"category": [column(ann, "Sales", "Manager")], "value": [column(ann, "Sales", "Amount")]}
    insert(ann, table="Sales", channels=chosen)
    shows(ann, CHART_ON_SHEET, ["Amount"], ["Kim", "Lee", "Kim"])
    remember(world)


@given('Value of the chart is "Amount" and "Costs"')
def _two_of_the_chart(world: World) -> None:
    ann = world.ann
    (chart,) = ask(ann, "charts")
    definition = {key: chart[key] for key in ("title", "legend", "subplots")}
    definition["subplots"][0]["channels"]["value"] = [column(ann, "Sales", name) for name in ("Amount", "Costs")]
    ask(ann, "update_chart", id=chart["id"], definition=definition)
    shows(ann, CHART_ON_SHEET, ["Amount", "Costs"])


@given("I inserted a chart of the cells Sheet1!A1:D4 with only Costs for Value")
def _chosen_cells(world: World) -> None:
    insert(world.ann, cells="A1:D4", channels={"value": [3]})
    shows(world.ann, CHART_ON_SHEET, ["Costs"])
    remember(world)


@given("I inserted a chart of the cells Sheet1!A1:D4")
def _cells(world: World) -> None:
    insert(world.ann, cells="A1:D4")
    shows(world.ann, CHART_ON_SHEET, ["Amount", "Costs"])
    remember(world)


@given('I inserted a chart of "Sales" with only Amount for Value')
def _amount(world: World) -> None:
    insert(world.ann, table="Sales", channels={"value": [column(world.ann, "Sales", "Amount")]})
    shows(world.ann, CHART_ON_SHEET, ["Amount"])


@when("I insert a column between Manager and Amount")
def _insert_column(world: World) -> None:
    edit(world.ann, "col", 2, insert=True)


@when("I insert a column before Costs")
def _insert_before_costs(world: World) -> None:
    edit(world.ann, "col", 3, insert=True)


@when("I delete the column Amount")
def _delete_column(world: World) -> None:
    edit(world.ann, "col", 2, insert=False)


@when("I insert a row above row 1")
@when("I insert a row above row 1 of Sheet1")
def _insert_row(world: World) -> None:
    edit(world.ann, "row", 0, insert=True)


@when("I undo")
def _undo(world: World) -> None:
    says(world.ann, CHART_ON_SHEET, "is gone")
    world.ann.page.locator("[role=grid]").focus()
    world.ann.page.keyboard.press("Control+z")


@when('I type "Turnover" over "Amount" in C1')
def _retype(world: World) -> None:
    type_cells(world.ann, {"C1": "Turnover"})


@then("the chart shows what it showed before")
@then("the chart on the slide shows what it showed before")
def _as_before(world: World) -> None:
    ann = world.ann
    where = chart_place(ann)
    ann.page.wait_for_selector(f"{where} {PLOT}")
    ann.page.wait_for_timeout(300)  # (long enough for a figure that shows something else to have come)
    eventually(lambda: same((series(ann, where), categories(ann, where)), world.seen))


@then('the chart has the same bars, and the series is called "Turnover"')
def _renamed(world: World) -> None:
    shows(world.ann, CHART_ON_SHEET, ["Turnover"], world.seen[1])
    same(list(series(world.ann, CHART_ON_SHEET).values()), list(world.seen[0].values()))


@then("the chart says that the column for Value was deleted")
def _says_deleted(world: World) -> None:
    says(world.ann, CHART_ON_SHEET, "The column for “Value” is gone")


@then("no other column took its place")
def _no_other(world: World) -> None:
    same(series(world.ann, CHART_ON_SHEET), {})


def open_the_chart(world: World) -> None:
    ann = world.ann
    ann.page.locator(CHART_ON_SHEET).first.click(button="right")
    ann.page.locator(f"{OBJECT_MENU} [role=menuitem]", has_text="Chart…").click()
    panel(ann).wait_for()


@then("the panel, opened on the chart, says that a column of Value was deleted")
def _panel_one_gone(world: World) -> None:
    open_the_chart(world)
    panel_says(world.ann, "A column for “Value” is gone")


# ------------------------------------------------------------------------------------------------ results of queries
@given(parsers.re(r"F1 holds =SQL.*"))
def _query(world: World) -> None:
    write(world.ann, {"F1": QUERY.format(spent="Spent")})


@given('its result is named "PerRegion"')
def _result(world: World) -> None:
    anchor = {"sheet": first_sheet(world.ann), "row": 0, "col": 5}
    ask(world.ann, "define_name", definition={"name": "PerRegion", "anchor": anchor})


@given('I inserted a chart of "PerRegion" with only Spent for Value')
def _of_the_result(world: World) -> None:
    insert(world.ann, table="PerRegion", channels={"value": ["Spent"]})
    shows(world.ann, CHART_ON_SHEET, ["Spent"])


@when('I change the query to call Spent "Outlay"')
def _outlay(world: World) -> None:
    write(world.ann, {"F1": QUERY.format(spent="Outlay")})


@then('the chart says that "PerRegion" has no column "Spent"')
def _no_such_column(world: World) -> None:
    says(world.ann, CHART_ON_SHEET, "“PerRegion” has no column “Spent”")


@then("the panel, opened on the chart, suggests AS to give a column of the query that name")
def _suggests_as(world: World) -> None:
    open_the_chart(world)
    panel_says(world.ann, "Write AS in the query to give a column that name")


@given('I changed the query to one with two columns called "Total"')
def _two_totals(world: World) -> None:
    write(world.ann, {"F1": QUERY.format(spent="Total")})


@then("neither of them can be chosen, and the panel suggests AS")
def _neither(world: World) -> None:
    ann = world.ann
    labels = [text.strip() for text in columns_of(ann, "Value").locator("label").all_inner_texts()]
    same(labels, ["Automatic"])
    assert panel(ann).locator("[data-testid=chart-same-named]", has_text="Write AS in the query").is_visible()


# ------------------------------------------------------------------------------------------------ cells that follow
@given("I moved the chart to a slide")
def _to_a_slide(world: World) -> None:
    ann = world.ann
    (chart,) = [o for o in ask(ann, "objects", sheet=first_sheet(ann))["objects"] if o["kind"] == "chart"]
    ask(ann, "move_to_slide", object=chart["id"])
    pick_tab(ann, "Slide 1")
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")


@when("Ben inserts a row above row 1")
def _ben_inserts(world: World) -> None:
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    edit(ben, "row", 0, insert=True)


@then("the source reads Sheet1!A2:D5 and the preview shows what it showed before")
def _source_followed(world: World) -> None:
    ann = world.ann
    source = panel(ann).get_by_label("Source")
    eventually(lambda: same(source.evaluate("el => el.selectedOptions[0].textContent.trim()"), "Cells Sheet1!A2:D5"))
    ann.page.wait_for_timeout(500)  # (a preview of the cells as they were would have come by now)
    eventually(lambda: same((series(ann), categories(ann)), world.seen))
    assert span(ann, "A2:D5")["first"]["row"] == 1


# ------------------------------------------------------------------------------------------------ axis titles
@given(parsers.re(r'the chart panel is open on "Sales" with only Amount for Value and the title "Euro" for the Y axis'))
def _euro(world: World) -> None:
    _open_with(world, "Sales", "Amount")
    title_field(world, "y").fill("Euro")
    eventually(lambda: same(figure(world.ann, PREVIEW)["y"], "Euro"))


def title_field(world: World, axis: str):
    return panel(world.ann).locator(f"[data-testid=chart-title-{axis}]")


@then('the title of the Y axis reads "Turnover"')
def _turnover(world: World) -> None:
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET)["y"], "Turnover"))


@then('the field of the Y axis is empty, with the placeholder "Amount"')
def _placeholder(world: World) -> None:
    field = title_field(world, "y")
    eventually(lambda: same((field.input_value(), field.get_attribute("placeholder")), ("", "Amount")))


@when("I clear that title")
def _clear(world: World) -> None:
    title_field(world, "y").fill("")


@then('the title of the Y axis in the preview reads "Amount"')
def _automatic_again(world: World) -> None:
    eventually(lambda: same(figure(world.ann, PREVIEW)["y"], "Amount"))


@when("I say that the X axis has no title")
def _no_title(world: World) -> None:
    panel(world.ann).locator("label.check", has_text="X axis title").locator("input").uncheck()


@then("the preview has no title at the X axis")
def _none(world: World) -> None:
    eventually(lambda: same(figure(world.ann, PREVIEW)["x"], ""))
    assert title_field(world, "x").is_disabled()


@then("after I inserted the chart and retyped A1 it still has none")
def _still_none(world: World) -> None:
    ann = world.ann
    insert_it(ann)
    go_to(ann, "F20")  # (the chart covers the cells of its place)
    type_cells(ann, {"A1": "Area"})
    ann.page.locator(".cell", has_text=re.compile("^Area$")).wait_for()
    ann.page.wait_for_timeout(300)
    same(figure(ann, CHART_ON_SHEET)["x"], "")
