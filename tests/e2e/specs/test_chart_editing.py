"""Changing a chart: the steps of ``claudiaoffice-log/specs/computes/chart-editing.feature`` (E6.33 slice A, D1876).

The chart a scenario starts from, and what other people do, go through the document's own connection; what I do in the
panel, the menus and with the keyboard is done on the page. A change that has not reached my window is one whose events
are held back on the way to it."""

from __future__ import annotations

import json
import re

import pytest
from chart_world import (
    PLOT,
    PREVIEW,
    SUBMIT,
    area,
    ask,
    categories,
    chart_place,
    edit,
    figure,
    first_sheet,
    insert,
    panel,
    panel_says,
    same,
    series,
    shows,
    table,
    write,
    write_rows,
)
from conftest import Person, World, eventually
from fonts_world import connected
from playwright.sync_api import TimeoutError as PlaywrightTimeoutError
from pytest_bdd import given, parsers, scenarios, then, when
from test_computes_slides import (
    CHART_ON_SHEET,
    CHART_ON_SLIDE,
    OBJECT_MENU,
    assert_close,
    box_in,
    go_to,
    menu_entries,
    object_menu,
    pick_tab,
)
from things import insert_picture

scenarios("../../../claudiaoffice-log/specs/computes/chart-editing.feature")

TITLE = "Title (optional)"
MOST_TABS = 40  # the menu has fewer entries than this


@pytest.fixture
def world(suite_world: World) -> World:
    """Every scenario here runs on the server of all three apps."""
    return suite_world


class Seen:
    """What a scenario remembers between its steps."""

    box: dict | None = None  # where the chart was, and how big
    entries = 0  # how many steps the history had
    before: dict | None = None  # what the chart showed
    preview: dict | None = None  # what the preview showed


@pytest.fixture
def seen() -> Seen:
    return Seen()


# ------------------------------------------------------------------------------------------------ the document
@given('a new computes document "sales" in which I am Ann, an owner')
def _new_workbook(world: World) -> None:
    world.join("Ann", app="computes").create()


@given('Sheet1 has "Region" and "Amount" in A1 and B1, and East 300, West 120 and North 70 below them')
def _sales(world: World) -> None:
    write(world.ann, {"A1": "Region", "B1": "Amount"})
    write_rows(world.ann, "AB", [("East", "300"), ("West", "120"), ("North", "70")])


@given('a bar chart "Chart 1" of A1:B4 with the title "Sales" floats on Sheet1')
def _chart(world: World, seen: Seen) -> None:
    insert(world.ann, "Chart 1", cells="A1:B4", title="Sales")
    shows(world.ann, CHART_ON_SHEET, ["Amount"], ["East", "West", "North"])
    remember(world, seen)


def remember(world: World, seen: Seen) -> None:
    ann = world.ann
    seen.box = box_in(ann, CHART_ON_SHEET, ".viewport")
    seen.entries = steps_in_history(ann)
    seen.before = figure(ann, CHART_ON_SHEET)


def steps_in_history(person: Person) -> int:
    return len(ask(person, "log"))


@given("I moved the chart to a slide")
def _to_a_slide(world: World, seen: Seen) -> None:
    ann = world.ann
    ask(ann, "move_to_slide", object=the_chart(ann)["id"])
    pick_tab(ann, "Slide 1")
    ann.page.wait_for_selector(f"{CHART_ON_SLIDE} {PLOT}")
    seen.entries = steps_in_history(ann)


@given('D1:E4 is the table "Costs", and the columns A and B were deleted')
def _columns_gone(world: World) -> None:
    ann = world.ann
    write(ann, {"D1": "Town", "E1": "Cost", "D2": "Ulm", "E2": "5", "D3": "Bonn", "E3": "6", "D4": "Trier", "E4": "7"})
    table(ann, "Costs", "D1:E4")
    edit(ann, "col", 0, insert=False, count=2)


@given('a chart "Chart 2" of A1:B3 is on Sheet1 and the panel is open on "Chart 1"')
def _two_charts_and_the_panel(world: World, seen: Seen, request) -> None:
    _second_chart(world)
    _open_on_the_chart(world, seen, request)


@given('a chart "Chart 2" of A1:B3 is on Sheet1')
def _second_chart(world: World) -> None:
    ann = world.ann
    ask(
        ann,
        "insert_chart",
        definition=definition_of(ann, the_chart(ann), title="Two"),
        show_as="sheet",
        place={"sheet": first_sheet(ann), "row": 8, "col": 7, "w": 400, "h": 300},
        name="Chart 2",
    )
    eventually(lambda: same(ann.page.locator(f"{CHART_ON_SHEET} {PLOT}").count(), 2))


def objects(person: Person) -> list[dict]:
    found = []
    for tab in ask(person, "tabs"):
        params = {tab["kind"]: tab["id"]}
        found += ask(person, "slide" if tab["kind"] == "slide" else "objects", **params)["objects"]
    return found


def the_chart(person: Person, name: str = "Chart 1") -> dict:
    (found,) = [one for one in objects(person) if one.get("name") == name]
    return found


def definition_of(person: Person, chart: dict, **changes) -> dict:
    (found,) = [one for one in ask(person, "charts") if one["id"] == chart["ref"]]
    return {**{key: found[key] for key in ("title", "legend", "subplots")}, **changes}


def redefine(person: Person, **changes) -> None:
    chart = the_chart(person)
    ask(person, "update_chart", id=chart["ref"], definition=definition_of(person, chart, **changes))


# ------------------------------------------------------------------------------------------------ opening
def open_menu(person: Person, name: str = "Chart 1") -> None:
    """The context menu of a chart, opened left of the middle of its plot."""
    if person.page.locator(CHART_ON_SLIDE).count():
        return object_menu(person, CHART_ON_SLIDE)
    where = f"[data-object={the_chart(person, name)['id']}]"
    box = person.page.locator(where).bounding_box()
    assert box
    person.page.locator(where).click(button="right", position={"x": box["width"] * 0.5, "y": box["height"] * 0.5})
    person.page.wait_for_selector(OBJECT_MENU)
    return None


def choose_chart(person: Person, name: str = "Chart 1") -> None:
    open_menu(person, name)
    person.page.locator(f"{OBJECT_MENU} [role=menuitem]", has_text="Chart…").click()
    person.page.wait_for_selector(OBJECT_MENU, state="detached")


@when(parsers.re(r'I choose "Chart…" in the context menu of (?:the chart|"(?P<name>[^"]+)")$'))
def _choose_chart(world: World, name: str | None) -> None:
    choose_chart(world.ann, name or "Chart 1")


@given("the panel is open on the chart")
@given("the panel is open on it")
@given("I moved the chart to a slide and the panel is open on it")
def _open_on_the_chart(world: World, seen: Seen, request) -> None:
    if "slide" in request.node.name and not world.ann.page.locator(CHART_ON_SLIDE).count():
        _to_a_slide(world, seen)
    choose_chart(world.ann)
    panel(world.ann).wait_for()
    shows(world.ann, PREVIEW, ["Amount"])


@given(parsers.re(r'the panel is open on (?:the chart|"Chart 1") and I typed the title "(?P<title>[^"]+)"'))
@given(parsers.parse('I opened the panel on the chart and typed the title "{title}"'))
def _open_and_type(world: World, seen: Seen, request, title: str) -> None:
    _open_on_the_chart(world, seen, request)
    type_title(world.ann, title)


@given("I opened the panel anew and changed nothing")
def _anew(world: World, seen: Seen, request) -> None:
    world.ann.page.keyboard.press("Escape")
    panel(world.ann).wait_for(state="detached")
    _open_on_the_chart(world, seen, request)


def type_title(person: Person, title: str) -> None:
    panel(person).get_by_label(TITLE).fill(title)
    eventually(lambda: same(figure(person, PREVIEW)["title"], title))


def title_in_panel(person: Person) -> str:
    return panel(person).get_by_label(TITLE).input_value()


def source_in_panel(person: Person) -> str:
    return panel(person).get_by_label("Source").evaluate("el => el.selectedOptions[0].textContent.trim()")


@then('the panel "Change chart" is open, with the source Sheet1!A1:B4 and the title "Sales"')
def _is_open(world: World) -> None:
    ann = world.ann
    ann.page.get_by_role("region", name="Change chart").wait_for()
    eventually(lambda: same((source_in_panel(ann), title_in_panel(ann)), ("Cells Sheet1!A1:B4", "Sales")))


@then("the preview shows what the chart shows")
def _preview_is_the_chart(world: World, seen: Seen) -> None:
    ann = world.ann
    ann.page.wait_for_selector(f"{PREVIEW} {PLOT}")
    eventually(lambda: same(figure(ann, PREVIEW), seen.before))


@then('it has "Update" in the place of "Insert", and no "Show as"')
def _update_button(world: World) -> None:
    ann = world.ann
    same(ann.page.locator(SUBMIT).inner_text().strip(), "Update")
    same(panel(ann).get_by_text("Show as").count(), 0)


@when('I select the chart and choose "Chart…" using the keyboard alone')
def _by_keyboard(world: World) -> None:
    ann = world.ann
    ann.page.locator("[role=grid]").focus()
    ann.page.keyboard.press("Control+Alt+PageDown")
    ann.page.wait_for_selector(f"{CHART_ON_SHEET}.selected")
    ann.page.keyboard.press("ContextMenu")
    try:
        ann.page.wait_for_selector(OBJECT_MENU, timeout=2000)
    except PlaywrightTimeoutError:  # Firefox under Playwright presses the key without making its event: make it
        ann.page.locator("[role=grid]").evaluate(
            "el => el.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true}))"
        )
        ann.page.wait_for_selector(OBJECT_MENU)
    for _ in range(MOST_TABS):  # Down, not Tab: Tab leaves a menu (its entries rove, UX-138)
        if (ann.page.evaluate("document.activeElement.textContent") or "").strip().startswith("Chart…"):
            break
        ann.page.keyboard.press("ArrowDown")
    else:
        raise AssertionError('the keys never came to "Chart…" in the menu')
    ann.page.keyboard.press("Enter")


@then("the panel is open, and the focus is in it")
def _focused(world: World) -> None:
    panel(world.ann).wait_for()
    eventually(lambda: same(panel(world.ann).evaluate("el => el.contains(document.activeElement)"), True))


@when("I open the context menu of a picture")
def _picture(world: World) -> None:
    ann = world.ann
    go_to(ann, "J2")
    insert_picture(ann)
    eventually(lambda: same([one["kind"] for one in objects(ann)].count("image"), 1))
    (picture,) = [one for one in objects(ann) if one["kind"] == "image"]
    ann.page.locator(f"[data-object={picture['id']}]").click(button="right")
    ann.page.wait_for_selector(OBJECT_MENU)


@then('it does not offer "Chart…"')
def _not_offered(world: World) -> None:
    assert "Chart…" not in menu_entries(world.ann)


@given('I am a viewer of "sales"')
def _viewer(world: World) -> None:
    vera = world.join("Vera")
    world.ann.share(vera, "viewer")
    vera.open()
    vera.wait_until_open()


@then('the context menu of the chart does not offer "Chart…"')
def _viewer_cannot(world: World) -> None:
    vera = world.people["Vera"]
    where = f"[data-object={the_chart(vera)['id']}]"
    vera.page.wait_for_selector(f"{where} {PLOT}")
    vera.page.locator(where).click(button="right")
    vera.page.wait_for_selector("[role=menu]")
    entry = vera.page.locator("[role=menuitem]", has_text="Chart…")
    assert entry.count() == 0 or entry.get_attribute("aria-disabled") == "true" or entry.is_disabled()


@then('the name of the chart reads "Chart 1"')
def _name_reads(world: World) -> None:
    same(panel(world.ann).get_by_label("Name of the chart").input_value(), "Chart 1")


# ------------------------------------------------------------------------------------------------ updating
@when(parsers.parse('I type the title "{title}"'))
def _type(world: World, title: str) -> None:
    type_title(world.ann, title)


@then(parsers.parse('the preview has the title "{title}"'))
def _preview_title(world: World, title: str) -> None:
    eventually(lambda: same(figure(world.ann, PREVIEW)["title"], title))


@then(parsers.parse('the chart still has the title "{title}", and the history has no new entry'))
def _untouched(world: World, seen: Seen, title: str) -> None:
    same(figure(world.ann, CHART_ON_SHEET)["title"], title)
    same(steps_in_history(world.ann), seen.entries)


@when('I type the title "Sales by region", switch the gridlines off and update the chart')
def _change_and_update(world: World, seen: Seen) -> None:
    ann = world.ann
    type_title(ann, "Sales by region")
    panel(ann).get_by_label("Gridlines").uncheck()
    eventually(lambda: same(figure(ann, PREVIEW)["grid"], False))
    seen.preview = figure(ann, PREVIEW)
    update(ann)


def update(person: Person) -> None:
    person.page.click(f"{SUBMIT}:enabled")
    panel(person).wait_for(state="detached")


@then("the panel is closed")
def _closed(world: World) -> None:
    panel(world.ann).wait_for(state="detached")


@then("the chart shows what the preview showed, at the place and in the size it had")
def _as_previewed(world: World, seen: Seen) -> None:
    ann = world.ann
    eventually(lambda: same(figure(ann, CHART_ON_SHEET), seen.preview))
    assert_close(box_in(ann, CHART_ON_SHEET, ".viewport"), seen.box)


@then("the history has one new entry")
def _one_entry(world: World, seen: Seen) -> None:
    same(steps_in_history(world.ann), seen.entries + 1)


@given("I changed the title, the source and the gridlines of the chart in one Update")
def _three_changes(world: World, seen: Seen, request) -> None:
    ann = world.ann
    _open_on_the_chart(world, seen, request)
    go_to(ann, "A1:B3")
    panel(ann).get_by_role("button", name="Use selection").click()
    type_title(ann, "Sales by region")
    panel(ann).get_by_label("Gridlines").uncheck()
    update(ann)
    shows(ann, CHART_ON_SHEET, ["Amount"], ["East", "West"])


@when("I undo")
@when("I undo that step while the panel is open")
def _undo(world: World) -> None:
    ann = world.ann
    ann.page.locator("[role=grid]").focus()
    ann.page.keyboard.press("Control+z")


@then("the chart shows what it showed before")
def _as_before(world: World, seen: Seen) -> None:
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET), seen.before))


@when("I press Esc")
def _escape(world: World) -> None:
    world.ann.page.keyboard.press("Escape")


@then('the panel is closed and the chart has the title "Sales"')
def _discarded(world: World) -> None:
    _closed(world)
    same(figure(world.ann, CHART_ON_SHEET)["title"], "Sales")


@then('"Update" is greyed')
def _greyed(world: World) -> None:
    eventually(lambda: same(world.ann.page.locator(SUBMIT).is_disabled(), True))


@then("when I type another title it is not")
def _not_greyed(world: World) -> None:
    type_title(world.ann, "Another")
    eventually(lambda: same(world.ann.page.locator(SUBMIT).is_enabled(), True))


@when('I type the name "Regions" and the title "Sales by region", update the chart and undo')
def _name_and_undo(world: World) -> None:
    ann = world.ann
    panel(ann).get_by_label("Name of the chart").fill("Regions")
    type_title(ann, "Sales by region")
    update(ann)
    eventually(lambda: same(the_chart(ann, "Regions")["kind"], "chart"))
    _undo(world)


@then('the chart is called "Chart 1" and has the title "Sales"')
def _called_as_before(world: World) -> None:
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET)["title"], "Sales"))
    same(the_chart(world.ann)["name"], "Chart 1")


@when('I select A1:B3, choose "Use selection" and update the chart')
def _use_selection(world: World) -> None:
    go_to(world.ann, "A1:B3")
    panel(world.ann).get_by_role("button", name="Use selection").click()
    shows(world.ann, PREVIEW, ["Amount"], ["East", "West"])
    update(world.ann)


@then("the chart has the categories East and West")
def _two_categories(world: World) -> None:
    shows(world.ann, CHART_ON_SHEET, ["Amount"], ["East", "West"])


@then("the panel says that the cells of the chart were deleted")
def _cells_deleted(world: World) -> None:
    panel_says(world.ann, "The cells of this chart were deleted")
    same(world.ann.page.locator(SUBMIT).is_disabled(), True)


@then('when I choose the source "Costs" I can update the chart')
def _give_others(world: World) -> None:
    ann = world.ann
    source = panel(ann).get_by_label("Source")
    label = source.locator("option", has_text=re.compile("^Costs")).text_content().strip()
    source.select_option(label=label)
    update(ann)
    shows(ann, CHART_ON_SHEET, ["Cost"], ["Ulm", "Bonn", "Trier"])


@when('I type the title "Sales by region" and update the chart')
def _title_and_update(world: World) -> None:
    type_title(world.ann, "Sales by region")
    update(world.ann)


@then("the chart still reads Sheet1!A1:B4")
def _still_reads(world: World) -> None:
    ann = world.ann
    eventually(lambda: same(figure(ann, chart_place(ann))["title"], "Sales by region"))
    cells = definition_of(ann, the_chart(ann))["subplots"][0]["source"]["range"]
    got = [cells[end][axis] for end in ("first", "last") for axis in ("row", "col")]
    same(got, list(area("A1:B4")))


# ------------------------------------------------------------------------------------------------ one panel
@then('the panel shows "Chart 2"')
def _shows_other(world: World) -> None:
    eventually(lambda: same(panel(world.ann).get_by_label("Name of the chart").input_value(), "Chart 2"))
    same(title_in_panel(world.ann), "Two")


@then('the panel still shows "Chart 1" with the title "Sales by region"')
@then('the panel still shows "Chart 1", and says that I have to update or cancel it first')
def _stays(world: World) -> None:
    ann = world.ann
    panel(ann).get_by_role("alert").get_by_text("Update or cancel this change first.").wait_for()
    same(panel(ann).get_by_label("Name of the chart").input_value(), "Chart 1")
    same(title_in_panel(ann), "Sales by region")
    same(panel(ann).evaluate("el => el.contains(document.activeElement)"), True)


@then("it says that I have to update or cancel it first")
def _says_first(world: World) -> None:
    panel_says(world.ann, "Update or cancel this change first.")


@when("I choose Insert ▸ Chart…")
def _insert_menu(world: World) -> None:
    world.ann.menu("Insert", "Chart…")


# ------------------------------------------------------------------------------------------------ with others
@given("Ben, an editor, has the document open")
def _ben(world: World) -> None:
    ben = world.join("Ben")
    world.ann.share(ben, "editor")
    ben.open()
    ben.wait_until_open()


def ben_of(world: World) -> Person:
    return world.people["Ben"]


@when(parsers.parse('Ben gives the chart the title "{title}"'))
@given(parsers.re(r'Ben gave the chart the title "(?P<title>\w+)"$'))
def _ben_titles(world: World, title: str) -> None:
    redefine(ben_of(world), title=title)


@given('Ben gave the chart the title "Theirs" and no legend')
def _ben_titles_and_legend(world: World) -> None:
    redefine(ben_of(world), title="Theirs", legend=False)


#: Whether one sees an element, however far down its panel is scrolled.
IN_SIGHT = """el => { const at = el.getBoundingClientRect()
    return el.contains(document.elementFromPoint((at.left + at.right) / 2, (at.top + at.bottom) / 2)) }"""


def asked(world: World, words: str) -> None:
    """The panel says who changed the chart, and offers the two ways, where one sees them."""
    said = panel(world.ann).locator("[data-testid=chart-conflict]")
    said.get_by_text(words).wait_for()
    same([b.strip() for b in said.locator("button").all_inner_texts()], ["Load theirs", "Keep mine"])
    same(said.evaluate(IN_SIGHT), True)


@then('the panel says that Ben changed this chart, and offers "Load theirs" and "Keep mine"')
def _says_ben(world: World) -> None:
    asked(world, "ben changed this chart.")


@then('the panel says that this chart was changed, and offers "Load theirs" and "Keep mine"')
def _says_changed(world: World) -> None:
    asked(world, "This chart was changed.")


@then('the panel offers "Load theirs" and "Keep mine"')
def _offers(world: World) -> None:
    release(world)
    asked(world, "changed this chart.")


@then('"Update" is greyed until I choose')
def _until_chosen(world: World) -> None:
    same(world.ann.page.locator(SUBMIT).is_disabled(), True)
    answer(world, "Keep mine")
    eventually(lambda: same(world.ann.page.locator(SUBMIT).is_enabled(), True))


def answer(world: World, choice: str) -> None:
    panel(world.ann).get_by_role("button", name=choice).click()
    panel(world.ann).locator("[data-testid=chart-conflict]").wait_for(state="detached")


@when('I choose "Load theirs"')
def _load(world: World) -> None:
    answer(world, "Load theirs")


@then('the title in the panel is "Theirs" and nothing of mine is left')
def _theirs(world: World) -> None:
    same(title_in_panel(world.ann), "Theirs")
    same(world.ann.page.locator(SUBMIT).is_disabled(), True)


@then("I can change it and update the chart")
def _change_theirs(world: World) -> None:
    type_title(world.ann, "Ours")
    update(world.ann)
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET)["title"], "Ours"))


@when('I choose "Keep mine" and update the chart')
def _keep(world: World) -> None:
    answer(world, "Keep mine")
    update(world.ann)


@when('I choose "Keep mine", update the chart and undo')
def _keep_and_undo(world: World) -> None:
    _keep(world)
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET)["title"], "Mine"))
    _undo(world)


@then('the chart has the title "Mine" and the legend it had when I opened the panel')
def _mine(world: World) -> None:
    ann = world.ann
    eventually(lambda: same(figure(ann, CHART_ON_SHEET)["title"], "Mine"))
    now = definition_of(ann, the_chart(ann))
    same((now["title"], now["legend"]), ("Mine", True))


@then('the chart has the title "Theirs"')
def _has_theirs(world: World) -> None:
    same(definition_of(ben_of(world), the_chart(ben_of(world)))["title"], "Theirs")
    release(world)
    eventually(lambda: same(figure(world.ann, CHART_ON_SHEET)["title"], "Theirs"))


@given('Ben\'s change of the title to "Theirs" has not reached my window')
def _held_back(world: World, seen: Seen, request) -> None:
    """My window is opened again with its connection held: from now on no event reaches it until it is let through."""
    ann = world.ann
    held: list[str] = []
    state = {"holding": False}

    def route(ws) -> None:
        server = ws.connect_to_server()

        def from_server(message) -> None:
            if state["holding"] and isinstance(message, str) and "event" in json.loads(message):
                held.append(message)
            else:
                ws.send(message)

        server.on_message(from_server)
        state["let"] = lambda: [ws.send(message) for message in held]

    ann.page.route_web_socket(re.compile(r".*/ws$"), route)
    ann.reopen()
    ann.page.wait_for_selector(f"{CHART_ON_SHEET} {PLOT}")
    _open_on_the_chart(world, seen, request)
    type_title(ann, "Mine")
    state["holding"] = True
    world.held = state
    redefine(ben_of(world), title="Theirs")


def release(world: World) -> None:
    state = getattr(world, "held", None)
    if state and state["holding"]:
        state["holding"] = False
        state["let"]()


@when("I update the chart")
def _update(world: World) -> None:
    world.ann.page.click(f"{SUBMIT}:enabled")


@when("Ben deletes the chart")
@given("Ben deleted the chart")
def _ben_deletes(world: World) -> None:
    ben = ben_of(world)
    let_go(world)
    ask(ben, "remove_object", id=the_chart(ben)["id"])
    panel(world.ann).locator("[data-testid=chart-deleted]").wait_for()


@then('the panel says that the chart was deleted, and "Update" is greyed')
def _says_deleted(world: World) -> None:
    panel(world.ann).get_by_role("alert").get_by_text("This chart was deleted.").wait_for()
    same(world.ann.page.locator(SUBMIT).is_disabled(), True)


@when("Ben undoes that")
def _ben_undoes(world: World) -> None:
    connected(ben_of(world), ("undo", {}))


@then('I can update the chart, and the title in the panel is still "Mine"')
def _back(world: World) -> None:
    ann = world.ann
    panel(ann).locator("[data-testid=chart-deleted]").wait_for(state="detached")
    same(title_in_panel(ann), "Mine")
    update(ann)
    eventually(lambda: same(figure(ann, CHART_ON_SHEET)["title"], "Mine"))


@then('the title in the panel is "Theirs", and I am not asked to choose')
def _taken_over(world: World) -> None:
    eventually(lambda: same(title_in_panel(world.ann), "Theirs"))
    not_asked(world)


def let_go(world: World) -> None:
    """I select a cell: an object I have selected nobody else moves or deletes."""
    grid = world.ann.page.locator("[role=grid]")
    grid.focus()
    world.ann.page.keyboard.press("Escape")
    eventually(lambda: same(world.ann.page.locator(f"{CHART_ON_SHEET}.selected").count(), 0))


def not_asked(world: World) -> None:
    world.ann.page.wait_for_timeout(300)
    same(panel(world.ann).locator("[data-testid=chart-conflict]").count(), 0)


@then("I am not asked to choose")
def _not_asked(world: World) -> None:
    not_asked(world)


@when("Ben inserts a row above row 1")
def _ben_inserts(world: World) -> None:
    edit(ben_of(world), "row", 0, insert=True)


@then('the source in the panel reads Sheet1!A2:B5 and the title is still "Mine"')
def _followed(world: World) -> None:
    ann = world.ann
    eventually(lambda: same((source_in_panel(ann), title_in_panel(ann)), ("Cells Sheet1!A2:B5", "Mine")))
    eventually(lambda: same(categories(ann), ["East", "West", "North"]))


@when("Ben types 150 into B2")
def _ben_types(world: World) -> None:
    write(ben_of(world), {"B2": "150"})


@then("the preview shows East 150, and I am not asked to choose")
def _east(world: World) -> None:
    eventually(lambda: same(series(world.ann)["Amount"], [150, 120, 70]))
    not_asked(world)


@when("Ben moves the chart and makes it wider")
def _ben_moves(world: World) -> None:
    ben = ben_of(world)
    let_go(world)
    chart = the_chart(ben)
    ask(ben, "move_object", id=chart["id"], row=10, col=3)
    ask(ben, "resize_object", id=chart["id"], row=10, col=3, w=520, h=300)


@then("when I update the chart it stays where Ben put it")
def _stays_there(world: World) -> None:
    ann = world.ann
    update(ann)
    eventually(lambda: same(figure(ann, CHART_ON_SHEET)["title"], "Mine"))
    chart = the_chart(ann)
    same((chart["anchor"]["row"], chart["anchor"]["col"], chart["w"]), (10, 3, 520))


@given('the last step I made in the document was to give the chart the title "Sales"')
def _last_step(world: World, seen: Seen, request) -> None:
    ann = world.ann
    ann.page.keyboard.press("Escape")
    panel(ann).wait_for(state="detached")
    redefine(ann, title="Before")
    redefine(ann, title="Sales")
    eventually(lambda: same(figure(ann, CHART_ON_SHEET)["title"], "Sales"))
    _open_on_the_chart(world, seen, request)
    type_title(ann, "Mine")


@when("another owner makes me a viewer")
def _a_viewer_now(world: World) -> None:
    ann, ben = world.ann, ben_of(world)
    ask(ann, "propose_owner", name="ben", password=ann.password)
    ask(ben, "accept_owner", password=ben.password)
    eventually(lambda: same(any("owner" in notice for notice in ann.notices()), True))
    ann.page.wait_for_timeout(1500)  # (my window connects anew: a change that comes meanwhile would not reach it)
    ask(ben, "change_role", name="ann", role="viewer")
