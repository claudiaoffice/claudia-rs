"""What the steps of the chart panel's specs share (``chart-channels.feature``, ``chart-editing.feature``): what a
scenario starts from is put into the document through its own connection, and what a chart draws is read off Plotly's
drawing."""

from __future__ import annotations

import re

from conftest import Person, eventually
from fonts_world import connected
from test_computes_slides import CHART_ON_SHEET, CHART_ON_SLIDE, go_to

from claudia_computes.refs import column_index
from claudia_computes.testing import chart_definition

PANEL = "[data-testid=chart-panel]"
PREVIEW = "[data-testid=chart-preview]"
PLOT = ".js-plotly-plot"
SUBMIT = f"{PANEL} button[type=submit]"
PLACE = {"row": 8, "col": 1, "w": 480, "h": 300}


def ask(person: Person, method: str, **params):
    return connected(person, (method, params))[0]


def same(got: object, want: object) -> None:
    assert got == want, f"{got!r} is not {want!r}"


def corner(cell: str) -> tuple[int, int]:
    found = re.fullmatch(r"([A-Z]+)(\d+)", cell)
    assert found, cell
    return int(found[2]) - 1, column_index(found[1])


def area(cells: str) -> tuple[int, int, int, int]:
    first, _, last = cells.partition(":")
    return (*corner(first), *corner(last or first))


def write(person: Person, cells: dict[str, str]) -> None:
    """Type into cells of the first sheet, all at once."""
    typed = [{"row": corner(at)[0], "col": corner(at)[1], "input": words} for at, words in cells.items()]
    ask(person, "set_cells", sheet=first_sheet(person), cells=typed)


def write_rows(person: Person, columns: str, rows: list[tuple[str, ...]]) -> None:
    """Type rows into columns of the first sheet, from row 2 on."""
    write(person, {f"{c}{r}": v for r, row in enumerate(rows, start=2) for c, v in zip(columns, row, strict=True)})


def first_sheet(person: Person) -> str:
    return next(tab["id"] for tab in ask(person, "tabs") if tab["kind"] == "sheet")


def table(person: Person, name: str, cells: str, **said) -> None:
    row0, col0, row1, col1 = area(cells)
    where = {"sheet": first_sheet(person), "row0": row0, "col0": col0, "row1": row1, "col1": col1}
    ask(person, "define_name", definition={"name": name, "range": where, "header": True, **said})


def name_called(person: Person, name: str) -> dict:
    (found,) = [one for one in ask(person, "names")["names"] if one["name"] == name]
    return found


def column(person: Person, named: str, header: str) -> str:
    """What a channel points to the column ``header`` of the table ``named`` by."""
    draft = chart_definition(named=name_called(person, named)["id"])
    reading = ask(person, "preview_figure", draft=draft)["reading"]
    return next(one["pointer"] for one in reading["columns"] if one["name"] == header)


def span(person: Person, cells: str) -> dict:
    row0, col0, row1, col1 = area(cells)
    at = {"sheet": first_sheet(person), "row_abs": False, "col_abs": False}
    return {"first": {"row": row0, "col": col0, **at}, "last": {"row": row1, "col": col1, **at}}


def insert(person: Person, name: str = "Chart 1", **flat) -> dict:
    """A chart on the first sheet, below the cells; ``cells`` or ``table`` is its source."""
    if "cells" in flat:
        flat["range"] = span(person, flat.pop("cells"))
    if "table" in flat:
        flat["named"] = name_called(person, flat.pop("table"))["id"]
    place = {"sheet": first_sheet(person), **PLACE}
    made = ask(person, "insert_chart", definition=chart_definition(**flat), show_as="sheet", place=place, name=name)
    person.page.wait_for_selector(f"{CHART_ON_SHEET} {PLOT}")
    return made


def edit(person: Person, axis: str, at: int, *, insert: bool, count: int = 1) -> None:  # noqa: A002 (what it is called)
    ask(person, "structure", sheet=first_sheet(person), axis=axis, insert=insert, at=at, count=count)


def chart_place(person: Person) -> str:
    """Where the chart is shown: on the slide, or on the sheet."""
    return CHART_ON_SLIDE if person.page.locator(CHART_ON_SLIDE).count() else CHART_ON_SHEET


# ---------------------------------------------------------------------------------------------- what a chart draws
def figure(person: Person, where: str) -> dict:
    """What is drawn: the series, over what, the titles, and what the frame says when there is nothing to draw."""
    return person.page.eval_on_selector(
        f"{where} {PLOT}",
        """el => ({
          series: (el.data ?? []).map(t => [t.name, t.x.map(String), t.y]),
          title: el.layout?.title?.text ?? '', legend: el.layout?.showlegend ?? null,
          grid: el.layout?.yaxis?.showgrid ?? null,
          x: el.layout?.xaxis?.title?.text ?? '', y: el.layout?.yaxis?.title?.text ?? '',
          says: (el.layout?.annotations ?? []).map(a => a.text.replaceAll('<br>', ' ')).join(' '),
        })""",
    )


def series(person: Person, where: str = PREVIEW) -> dict[str, list]:
    return {name: values for name, _, values in figure(person, where)["series"]}


def categories(person: Person, where: str = PREVIEW) -> list[str]:
    drawn = figure(person, where)["series"]
    return drawn[0][1] if drawn else []


def shows(person: Person, where: str, names: list[str], over: list[str] | None = None) -> None:
    person.page.wait_for_selector(f"{where} {PLOT}", state="attached")

    def there() -> None:
        same(list(series(person, where)), names)
        if over is not None:
            same(categories(person, where), over)

    eventually(there)


def says(person: Person, where: str, *words: str) -> None:
    """The frame of a chart with nothing to draw says ``words``, on one line of paper after the other."""

    def there() -> None:
        said = figure(person, where)
        assert all(word in said["says"] for word in words), said
        same(said["series"], [])

    eventually(there)


# --------------------------------------------------------------------------------------------------------- the panel
def panel(person: Person):
    return person.page.locator(PANEL)


def panel_says(person: Person, words: str) -> None:
    panel(person).get_by_text(words).first.wait_for(state="attached", timeout=10000)


def kind_offered(person: Person, kind: str, purpose: str) -> None:
    """The picker offers ``kind`` as an icon, its tooltip saying the kind and what it is for (E6.33 #607)."""
    choice = panel(person).get_by_role("radio", name=kind, exact=True)
    choice.wait_for(state="attached")
    tip = panel(person).locator(f"#{choice.get_attribute('aria-describedby')}")
    same(tip.text_content().strip(), f"{kind} · {purpose}")


def pick_kind(person: Person, kind: str) -> None:
    """Choose ``kind`` as a person does: a press on its icon (the choice itself is out of sight)."""
    panel(person).get_by_role("radio", name=kind, exact=True).locator("xpath=..").click()


def kinds_offered(person: Person) -> list[str]:
    """The names of the kinds the picker offers, in its order."""
    choices = panel(person).locator("[data-testid=chart-kinds] input[type=radio]")
    return [choice.get_attribute("aria-label") or "" for choice in choices.all()]


def open_on(person: Person, cells: str) -> None:
    """Open the panel on cells, which are a table when they are exactly one."""
    go_to(person, cells)
    person.menu("Insert", "Chart…")
    panel(person).wait_for()
    person.page.wait_for_selector(f"{PREVIEW}[data-shows=figure] {PLOT}", state="attached")


def open_on_table(person: Person, name: str) -> None:
    region = name_called(person, name)["region"]
    sheet = chr(ord("A") + region["col0"]), chr(ord("A") + region["col1"])
    open_on(person, f"{sheet[0]}{region['row0'] + 1}:{sheet[1]}{region['row1'] + 1}")
    same(panel(person).get_by_label("Source").input_value()[:5], "name:")


def channel(person: Person, name: str):
    """The field of a channel: a list for one of many columns, a choice for another."""
    return panel(person).locator(f"[data-testid=chart-channel-{name.lower().split()[0]}]")


def channel_reads(person: Person, name: str) -> str:
    field = channel(person, name)
    if field.evaluate("el => el.tagName") == "SELECT":
        return field.evaluate("el => el.selectedOptions[0].textContent.trim()")
    return field.inner_text().strip()


def columns_of(person: Person, name: str):
    """The list of the columns of a channel of many, opened."""
    field = channel(person, name)
    if field.get_attribute("aria-expanded") != "true":
        field.click()
    opened = panel(person).locator(f"[data-testid=chart-columns-{name.lower()}]")
    opened.wait_for()
    return opened


def choose_only(person: Person, name: str, *wanted: str) -> None:
    """Choose the columns of a channel of many: only these."""
    opened = columns_of(person, name)
    for each in wanted:
        opened.get_by_label(each, exact=True).check()
    for box in opened.locator("label").all():
        words = box.inner_text().strip()
        if words not in (*wanted, "Automatic") and box.locator("input").is_checked():
            box.locator("input").uncheck()
    eventually(lambda: same(channel_reads(person, name), ", ".join(wanted)))


def choose(person: Person, name: str, column: str) -> None:
    channel(person, name).select_option(label=column)


def insert_it(person: Person) -> None:
    """Insert the chart of the panel onto the sheet shown."""
    panel(person).get_by_role("radio", name="A floating object on the sheet").check()
    person.page.click(f"{SUBMIT}:enabled")
    panel(person).wait_for(state="detached")
    person.page.wait_for_selector(f"{CHART_ON_SHEET} {PLOT}")
