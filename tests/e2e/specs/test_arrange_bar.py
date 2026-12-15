"""The arrange bar over a selection of several objects on a slide: the steps of
``claudiaoffice-log/specs/creates/arrange-bar.feature`` (E10.37, D2501 to D2511).

The shapes are put on the slide over Ann's second connection (``layout_lab.Lab``), each at the place and size its
scenario names, with its name as its words; where an object lies is then read from the page, in slide units (the slide
is 1600 units wide), from the frame the page draws it in. A colleague who takes hold of an object does so over a
connection of his own: no second browser is needed to hold something.
"""

from __future__ import annotations

import re
from collections.abc import Iterator

import pytest
from conftest import PASSWORD, World, eventually
from layout_lab import LOGO, Lab
from live import Session
from pytest_bdd import given, parsers, scenarios, then, when
from slide_objects import equal, history, notices
from websockets.sync.client import connect

scenarios("../../../claudiaoffice-log/specs/creates/arrange-bar.feature")

SLIDE = "[data-testid=slide]"
BAR = "[data-testid=arrange-bar]"
GHOST = "[data-testid=align-ghost]"
LINE = "[data-testid=align-line]"
SAID = "[data-testid=arrange-said]"
#: The buttons of the bar by the words of the spec; the bar names each with its "relative to" after it.
BUTTONS = {
    "Align left edges": "[data-edge=left]",
    "Align centres": "[data-edge=centre]",
    "Align right edges": "[data-edge=right]",
    "Align tops": "[data-edge=top]",
    "Align middles": "[data-edge=middle]",
    "Align bottoms": "[data-edge=bottom]",
    "Same width": "[data-measure=width]",
    "Same height": "[data-measure=height]",
    "Same size": "[data-measure=size]",
    "Distribute horizontally": "[data-distribute][data-axis=across]",
    "Distribute vertically": "[data-distribute][data-axis=down]",
    "Stack across": "[data-step=stack][data-axis=across]",
    "Dock across": "[data-step=dock][data-axis=across]",
    "Fill across": "[data-step=fill][data-axis=across]",
    "Stretch across": "[data-step=stretch][data-axis=across]",
    "Swap": "[data-swap]",
}
#: The choices of "relative to" by the words of the spec.
RELATIVE = {
    "relative to the anchor": "anchor",
    "relative to the selection": "selection",
    "relative to the slide": "slide",
    "relative to the content area": "content",
    "relative to the grid": "grid",
}
#: An object's frame in slide units, as the page draws it: [x, y, w, h]; null when it is not drawn.
FRAME_JS = """([slide, id]) => {
    const s = document.querySelector(slide)
    const k = parseFloat(s.style.width) / 1600
    const e = s.querySelector(`[data-id="${id}"]`)
    return e ? ['left', 'top', 'width', 'height'].map(p => Math.round(parseFloat(e.style[p]) / k)) : null
}"""


@pytest.fixture
def world(suite_world: World) -> World:
    """A presentation needs the server of all three apps."""
    return suite_world


@pytest.fixture
def scene() -> Iterator[dict]:
    """What a scenario remembers: Ann's presentation (``lab``), the objects by name, and what was before a step."""
    made: dict = {"ids": {}}
    yield made
    if "lab" in made:
        made["lab"].close()
    for closing in made.get("closing", []):
        closing()


# ------------------------------------------------------------------------------------------------- reading the page
def _lab(scene: dict) -> Lab:
    return scene["lab"]


def _page(scene: dict):
    return _lab(scene).ann.page


def _frame(scene: dict, name: str, selector: str = SLIDE) -> list[int] | None:
    return _page(scene).evaluate(FRAME_JS, [selector, scene["ids"][name]])


def _ghost(scene: dict, name: str) -> list[int] | None:
    """Where the ghost of ``name`` lies, in slide units; ``None`` without one."""
    return _page(scene).evaluate(
        """([slide, ghost, id]) => {
            const s = document.querySelector(slide)
            const k = parseFloat(s.style.width) / 1600
            const g = s.querySelector(`${ghost}[data-id="${id}"]`)
            return g ? ['left', 'top', 'width', 'height'].map(p => Math.round(parseFloat(g.style[p]) / k)) : null
        }""",
        [SLIDE, GHOST, scene["ids"][name]],
    )


def _line(scene: dict) -> tuple[bool, int] | None:
    """The preview's line: across the slide or down it, and where, in slide units; ``None`` without one."""
    return _page(scene).evaluate(
        """([slide, line]) => {
            const s = document.querySelector(slide)
            const k = parseFloat(s.style.width) / 1600
            const l = s.querySelector(line)
            if (!l) return null
            const across = l.classList.contains('across')
            return [across, Math.round(parseFloat(across ? l.style.top : l.style.left) / k)]
        }""",
        [SLIDE, LINE],
    )


def _frames(scene: dict) -> dict[str, list[int] | None]:
    return {name: _frame(scene, name) for name in scene["ids"]}


def _said(scene: dict) -> str:
    return _page(scene).locator(SAID).inner_text().strip()


def _remember(scene: dict) -> None:
    scene["before"] = _frames(scene)
    scene["entries"] = len(history(_lab(scene).ann))


def _slide(scene: dict) -> str:
    return _lab(scene).slides()[0]


def _object_of(scene: dict, name: str):
    return _page(scene).locator(f'{SLIDE} .obj[data-id="{scene["ids"][name]}"]')


# ------------------------------------------------------------------------------------------------- doing things
def _select(scene: dict, names: list[str]) -> None:
    """Press the objects in this order, the later ones with Shift held: the last is the one picked last."""
    page = _page(scene)
    page.keyboard.press("Escape")
    slide = page.locator(SLIDE).bounding_box()
    assert slide
    page.mouse.click(slide["x"] + slide["width"] - 10, slide["y"] + slide["height"] - 10)  # nothing lies there
    for i, name in enumerate(names):
        _object_of(scene, name).click(modifiers=["Shift"] if i else None)
    want = sorted(scene["ids"][name] for name in names)
    eventually(lambda: equal(sorted(_selected_ids(scene)), want))
    if len(names) > 1:
        page.locator(BAR).wait_for()
    _remember(scene)


def _selected_ids(scene: dict) -> list[str]:
    return _page(scene).locator(f"{SLIDE} .obj.selected").evaluate_all("es => es.map(e => e.dataset.id)")


def _button(scene: dict, words: str):
    return _page(scene).locator(f"{BAR} {BUTTONS[words]}")


def _choose(scene: dict, words: str) -> None:
    _remember(scene)
    # Swap stays pressable with too few or too many selected, to say that it needs two (aria-disabled, not disabled)
    _button(scene, words).click(force=words == "Swap")


def _relative(scene: dict, words: str) -> None:
    _page(scene).locator(f"{BAR} [data-testid=arrange-to]").select_option(RELATIVE[words])


def _moved(scene: dict, name: str) -> bool:
    return _frame(scene, name) != scene["before"][name]


def _new_entries(scene: dict) -> list[str]:
    return history(_lab(scene).ann)[scene["entries"] :]


def _put(scene: dict, name: str, x: int, y: int) -> None:
    _lab(scene).wire.ok("move_object", id=scene["ids"][name], x=x, y=y)
    eventually(lambda: equal(_frame(scene, name)[:2], [x, y]))


def _resize(scene: dict, name: str, w: int, h: int) -> None:
    x, y, *_ = _frame(scene, name)
    _lab(scene).wire.ok("resize_object", id=scene["ids"][name], x=x, y=y, w=w, h=h)
    eventually(lambda: equal(_frame(scene, name), [x, y, w, h]))


# ------------------------------------------------------------------------------------------------- background
@given(parsers.parse('a new creates presentation "{name}" in which I am Ann, an owner'))
def _new_presentation(world, scene, name):  # noqa: ARG001 (the document is named for the run, so that runs do not meet)
    scene["lab"] = Lab(world)


SHAPES = (
    'on its slide "{slide}" lie the shapes "{a}" at {ax:d}, {ay:d}, "{b}" at {bx:d}, {by:d}'
    ' and "{c}" at {cx:d}, {cy:d}, each {w:d} by {h:d}'
)


@given(parsers.parse(SHAPES))
def _three_shapes(scene, slide, a, ax, ay, b, bx, by, c, cx, cy, w, h):  # noqa: ARG001, PLR0913 - the spec names them
    lab = _lab(scene)
    on = _slide(scene)  # its name is only the spec's: the slide shown
    for name, x, y in ((a, ax, ay), (b, bx, by), (c, cx, cy)):
        made = lab.wire.ok("add_object", slide=on, kind="shape", shape="rectangle", x=x, y=y, w=w, h=h, text=name)
        scene["ids"][name] = made["object"]
    for name, x, y in ((a, ax, ay), (b, bx, by), (c, cx, cy)):
        eventually(lambda name=name, x=x, y=y: equal(_frame(scene, name), [x, y, w, h]))


# ------------------------------------------------------------------------------------------------- selecting
@given(parsers.re(r'I select "(?P<a>[^"]+)", then "(?P<b>[^"]+)", then "(?P<c>[^"]+)"$'))
@given(parsers.re(r'I select "(?P<a>[^"]+)", "(?P<b>[^"]+)" and "(?P<c>[^"]+)"$'))
@given(parsers.re(r'"(?P<a>[^"]+)", "(?P<b>[^"]+)" and "(?P<c>[^"]+)" are selected$'))
def _select_three(scene, a, b, c):
    _select(scene, [a, b, c])


@given(parsers.re(r'I select "(?P<a>[^"]+)", then "(?P<b>[^"]+)"$'))
@given(parsers.re(r'"(?P<a>[^"]+)" and "(?P<b>[^"]+)" are selected$'))
def _select_two(scene, a, b):
    _select(scene, [a, b])


@given(parsers.re(r'"(?P<a>[^"]+)" and "(?P<b>[^"]+)" are selected, "(?P<last>[^"]+)" picked last$'))
def _select_two_last(scene, a, b, last):
    _select(scene, [n for n in (a, b) if n != last] + [last])


@given(parsers.re(r'"(?P<a>[^"]+)", "(?P<b>[^"]+)" and "(?P<c>[^"]+)" are selected, "(?P<last>[^"]+)" picked last$'))
def _select_three_last(scene, a, b, c, last):
    _select(scene, [n for n in (a, b, c) if n != last] + [last])


@given(parsers.parse('only "{name}" is selected'))
def _select_one(scene, name):
    _select(scene, [name])


# ------------------------------------------------------------------------------------------------- the slide set up
@given(parsers.re(r'"(?P<name>[^"]+)" lies at (?P<x>\d+), (?P<y>\d+) instead$'))
def _lies_instead(scene, name, x, y):
    _put(scene, name, int(x), int(y))


@given(parsers.re(r'"(?P<a>[^"]+)" lies at (?P<ax>\d+), (?P<ay>\d+) and "(?P<b>[^"]+)" at (?P<bx>\d+), (?P<by>\d+)$'))
def _two_lie(scene, a, ax, ay, b, bx, by):  # noqa: PLR0913 - two places
    _put(scene, a, int(ax), int(ay))
    _put(scene, b, int(bx), int(by))


@given(parsers.re(r'"(?P<name>[^"]+)" is (?P<w>\d+) by (?P<h>\d+) instead$'))
def _sized_instead(scene, name, w, h):
    _resize(scene, name, int(w), int(h))


PICTURE_TOO = 'a picture "{picture}" {w:d} by {h:d} lies on the slide, and "{name}" is {rw:d} by {rh:d} instead'


@given(parsers.parse(PICTURE_TOO))
def _picture_too(scene, picture, w, h, name, rw, rh):  # noqa: PLR0913 - the picture and the other's size
    made = _lab(scene).wire.ok(
        "add_image", slide=_slide(scene), x=1000, y=600, w=w, h=h, data=LOGO, alt=picture, source_name="map.gif"
    )
    scene["ids"][picture] = made["object"]
    eventually(lambda: equal(_frame(scene, picture), [1000, 600, w, h]))
    _resize(scene, name, rw, rh)


@given(
    parsers.parse(
        'the slide "{slide}" follows a layout whose title and body placeholders lie from {left:d} to {right:d} across'
    )
)
def _content_layout(scene, slide, left, right):  # noqa: ARG001 (the slide shown is the one)
    lab, on = _lab(scene), _slide(scene)
    layout = lab.wire.ok("new_layout", copy_of="basic", name="Content", purpose="")["layout"]
    lab.wire.ok("set_slide_layout", slide=on, layout=layout)
    for purpose, y, h in (("Title", 40, 140), ("Body", 220, 560)):
        lab.wire.ok("add_placeholder", layout=layout, kind="text", purpose=purpose, x=left, y=y, w=right - left, h=h)
    # the empty boxes the slide gets in the placeholders lie over the shapes: the shapes come to the front, so that a
    # press reaches them (taking the boxes away would make the slide follow a copy of the layout, D1536)
    lab.wire.ok("restack_objects", ids=list(scene["ids"].values()), to="front")
    lab.show_in_page()
    for name in list(scene["ids"]):
        eventually(lambda name=name: equal(_frame(scene, name) is not None, True))


@given(parsers.parse('the slide "{slide}" follows the basic layout'))
def _basic_layout(scene, slide):  # noqa: ARG001 (the slide shown is the one)
    """A new presentation's slide follows the basic layout, which has no placeholder (D1530)."""
    equal(_lab(scene).wire.ok("slide", slide=_slide(scene))["layout"], "basic")


@given(parsers.parse('Ben has since taken hold of "{name}"'))
def _ben_holds(scene, name):
    """Ann's hold lapses (her second connection lets go of what she holds), and Ben takes hold of ``name``: the page
    still shows her selection, as it would after a hold that went quiet."""
    lab = _lab(scene)
    lab.wire.ok("add_user", name="ben", password=PASSWORD, role="editor")
    lab.wire.ok("unlock")
    url = f"{lab.world.url.replace('http', 'ws', 1)}/api/creates/docs/{lab.ann.document}/ws"
    socket = connect(url, open_timeout=30)
    scene.setdefault("closing", []).append(socket.close)
    ben = Session(socket)
    ben.hello(user="ben", password=PASSWORD)
    ben.ok("lock", regions=[{"kind": "objects", "holder": _slide(scene), "ids": [scene["ids"][name]]}])
    _remember(scene)


# ------------------------------------------------------------------------------------------------- choosing in the bar
@when(parsers.re(r'I choose "(?P<words>[^"]+)" in the arrange bar$'))
@when(parsers.re(r'I choose "(?P<words>(?!relative to|fixed gap)[^"]+)"$'))
def _choose_button(scene, words):
    _choose(scene, words)


@when(parsers.re(r'I choose "(?P<relative>relative to [^"]+)" and then "(?P<words>[^"]+)"$'))
def _relative_then(scene, relative, words):
    _relative(scene, relative)
    _choose(scene, words)


@when(parsers.re(r'I choose "(?P<relative>relative to [^"]+)"$'))
def _relative_only(scene, relative):
    _relative(scene, relative)


@when(parsers.parse('I choose "fixed gap", type {gap:d} as the gap and choose "{words}"'))
def _fixed_gap(scene, gap, words):
    page = _page(scene)
    page.locator(f"{BAR} [data-testid=arrange-spacing]").select_option("fixed")
    field = page.locator(f"{BAR} [data-testid=arrange-gap]")
    field.fill(str(gap))
    field.press("Tab")
    _choose(scene, words)


@when(parsers.re(r'I point at "(?P<words>[^"]+)"(?: in the arrange bar)?$'))
def _point_at(scene, words):
    _remember(scene)
    _button(scene, words).hover()


@when("I move the pointer off the bar")
def _pointer_off(scene):
    page = _page(scene)
    slide = page.locator(SLIDE).bounding_box()
    assert slide
    page.mouse.move(slide["x"] + slide["width"] - 10, slide["y"] + slide["height"] - 10)


@when(parsers.parse('I move the focus to "{words}" in the arrange bar'))
def _focus_button(scene, words):
    _remember(scene)
    _button(scene, words).focus()


@when(parsers.parse('I press the anchor pin\'s place on "{name}"'))
def _press_pin(scene, name):
    _page(scene).locator(f'[data-testid=anchor-pin][data-id="{scene["ids"][name]}"]').click()


@when('I undo it and choose "Stretch across" instead')
def _undo_then_stretch(scene):
    _undo(scene)
    eventually(lambda: equal(_frame(scene, "Heat"), [100, 200, 200, 150]))
    _choose(scene, "Stretch across")


@when("I move the focus into the arrange bar")
def _focus_into_bar(scene):
    _remember(scene)
    _page(scene).locator(f"{BAR} [tabindex='0']").first.focus()


def _undo(scene: dict) -> None:
    _page(scene).get_by_role("button", name="undo", exact=True).click()


# ------------------------------------------------------------------------------------------------- what is seen
@then(parsers.parse('the arrange bar shows above the selection, and "{name}" carries the anchor pin'))
def _bar_and_pin(scene, name):
    page = _page(scene)
    bar = page.locator(BAR).bounding_box()
    chosen = set(_selected_ids(scene))
    tops = [_object_of(scene, n).bounding_box()["y"] for n in scene["ids"] if scene["ids"][n] in chosen]
    assert bar and bar["y"] + bar["height"] <= min(tops), f"the bar {bar} is not above the selection (tops {tops})"
    _pin_on(scene, name)


@then(parsers.parse('"{name}" carries the anchor pin'))
def _pin_on(scene, name):
    pin = _page(scene).locator("[data-testid=anchor-pin].anchor")
    eventually(lambda: equal(pin.get_attribute("data-id"), scene["ids"][name]))
    assert "Anchor" in pin.inner_text()


@then(parsers.parse('"{a}", "{b}" and "{c}" all have their top at {top:d}, and "{still}" has not moved'))
def _all_tops(scene, a, b, c, top, still):
    for name in (a, b, c):
        eventually(lambda name=name: equal(_frame(scene, name)[1], top))
    assert not _moved(scene, still)


@then(parsers.parse('the history has one entry for it, and one undo puts "{a}" and "{b}" back'))
def _one_entry_and_undo(scene, a, b):
    eventually(lambda: equal(len(_new_entries(scene)), 1))
    _undo(scene)
    for name in (a, b):
        eventually(lambda name=name: equal(_frame(scene, name), scene["before"][name]))


@then(parsers.parse('the history has one entry for it, "{entry}"'))
def _one_named_entry(scene, entry):
    eventually(lambda: equal(len(_new_entries(scene)), 1))
    equal(_new_entries(scene)[0], entry, within=True)


@then(parsers.parse('a screen reader hears "{words}"'))
def _hears(scene, words):
    eventually(lambda: equal(_said(scene), words))


GHOSTS_AT_TOP = (
    'dashed ghosts show "{a}" and "{b}" with their top at {top:d}, and a dashed line runs across the slide at {at:d}'
)


@then(parsers.parse(GHOSTS_AT_TOP))
def _ghosts_at_top(scene, a, b, top, at):
    for name in (a, b):
        eventually(lambda name=name: equal((_ghost(scene, name) or [None, None])[1], top))
    eventually(lambda: equal(_line(scene), [True, at]))


@then("no object has moved, and the history has no new entry")
def _nothing_yet(scene):
    assert not any(_moved(scene, name) for name in scene["ids"])
    equal(_new_entries(scene), [])


@then("the ghosts and the line are gone")
def _ghosts_gone(scene):
    page = _page(scene)
    eventually(lambda: equal(page.locator(GHOST).count() + page.locator(LINE).count(), 0))


@then(
    parsers.parse(
        'a dashed ghost shows "{name}" with its left edge at {left:d}, and a dashed line runs down the slide at {at:d}'
    )
)
def _ghost_left(scene, name, left, at):
    eventually(lambda: equal((_ghost(scene, name) or [None])[0], left))
    eventually(lambda: equal(_line(scene), [False, at]))


@then("no object has moved until I press Enter")
def _not_until_enter(scene):
    assert not any(_moved(scene, name) for name in scene["ids"])
    _page(scene).keyboard.press("Enter")
    eventually(lambda: equal(any(_moved(scene, name) for name in scene["ids"]), True))


@then(parsers.parse("all three have their left edge at {left:d}"))
def _all_left(scene, left):
    for name in scene["ids"]:
        eventually(lambda name=name: equal(_frame(scene, name)[0], left))


@then(parsers.parse("all three have their right edge at {right:d}"))
def _all_right(scene, right):
    for name in scene["ids"]:
        eventually(lambda name=name: equal(_frame(scene, name)[0] + _frame(scene, name)[2], right))


@then(parsers.parse("all three have their bottom at {bottom:d}, the lowest bottom among them"))
def _all_bottom(scene, bottom):
    for name in scene["ids"]:
        eventually(lambda name=name: equal(_frame(scene, name)[1] + _frame(scene, name)[3], bottom))


@then(parsers.parse('the centres of "{a}" and "{b}" both lie on the slide\'s centre line'))
def _centred(scene, a, b):
    for name in (a, b):
        eventually(lambda name=name: equal(_frame(scene, name)[0] + _frame(scene, name)[2] // 2, 800))


@then(parsers.parse('"{name}" lies at {x:d}, {y:d}, and "{a}" and "{b}" have not moved'))
def _lies_others_still(scene, name, x, y, a, b):
    eventually(lambda: equal(_frame(scene, name)[:2], [x, y]))
    assert not _moved(scene, a) and not _moved(scene, b)


@then(parsers.parse('"{still}" has not moved, "{a}" lies at {ax:d} and "{b}" at {bx:d}, each 20 from "{anchor}"'))
def _fixed_gap_result(scene, still, a, ax, b, bx, anchor):  # noqa: PLR0913 - the spec names them
    eventually(lambda: equal([_frame(scene, a)[0], _frame(scene, b)[0]], [ax, bx]))
    assert not _moved(scene, still)
    rail = _frame(scene, anchor)
    equal(rail[0] - (_frame(scene, a)[0] + _frame(scene, a)[2]), 20)
    equal(_frame(scene, b)[0] - (rail[0] + rail[2]), 20)


@then(parsers.parse('"{a}" and "{b}" are {w:d} wide and still {h:d} high, at the places they were'))
def _same_width(scene, a, b, w, h):
    for name in (a, b):
        eventually(lambda name=name: equal(_frame(scene, name), [*scene["before"][name][:2], w, h]))


@then(parsers.parse("all three are {w:d} by {h:d}"))
def _all_sized(scene, w, h):
    for name in scene["ids"]:
        eventually(lambda name=name: equal(_frame(scene, name)[2:], [w, h]))


@then(parsers.parse('"{name}" is {w:d} wide and {h:d} high'))
def _sized(scene, name, w, h):
    eventually(lambda: equal(_frame(scene, name)[2:], [w, h]))


@then(parsers.parse('"{a}" lies at {ax:d}, "{b}" at {bx:d} and "{c}" at {cx:d} across, each at the height it had'))
def _row(scene, a, ax, b, bx, c, cx):  # noqa: PLR0913 - three places
    for name, x in ((a, ax), (b, bx), (c, cx)):
        eventually(lambda name=name, x=x: equal(_frame(scene, name)[:2], [x, scene["before"][name][1]]))


@then(parsers.parse('"{a}" ends at {end:d} across, "{b}" starts at {start:d}, and "{still}" has not moved'))
def _docked(scene, a, end, b, start, still):
    eventually(lambda: equal(_frame(scene, a)[0] + _frame(scene, a)[2], end))
    eventually(lambda: equal(_frame(scene, b)[0], start))
    assert not _moved(scene, still)


@then("each is at the height it had")
def _heights_kept(scene):
    for name in scene["ids"]:
        equal(_frame(scene, name)[1], scene["before"][name][1])


@then(parsers.parse('"{name}" lies from {left:d} to {right:d} across, {w:d} wide'))
def _spans(scene, name, left, right, w):
    eventually(lambda: equal([_frame(scene, name)[0], _frame(scene, name)[0] + _frame(scene, name)[2]], [left, right]))
    equal(_frame(scene, name)[2], w)


@then(parsers.parse('"{a}" lies at {ax:d}, {ay:d} and "{b}" at {bx:d}, {by:d}'))
def _two_places(scene, a, ax, ay, b, bx, by):  # noqa: PLR0913 - two places
    eventually(lambda: equal([_frame(scene, a)[:2], _frame(scene, b)[:2]], [[ax, ay], [bx, by]]))


@then(parsers.parse('nothing moves, and a screen reader hears "{words}"'))
def _nothing_and_hears(scene, words):
    _hears(scene, words)
    assert not any(_moved(scene, name) for name in scene["ids"])
    equal(_new_entries(scene), [])


@then("the content area is outlined, dashed, on the slide")
def _content_outlined(scene):
    page = _page(scene)
    area = page.locator("[data-testid=content-area]")
    area.wait_for()
    style = area.evaluate("e => getComputedStyle(e).outlineStyle")
    equal(style, "dashed")


@then(parsers.parse('"{a}" lies at the slide\'s left edge, "{c}" at its right edge, and "{b}" midway between them'))
def _spread_over_slide(scene, a, c, b):
    eventually(lambda: equal(_frame(scene, a)[0], 0))
    eventually(lambda: equal(_frame(scene, c)[0] + _frame(scene, c)[2], 1600))
    left_gap = _frame(scene, b)[0] - (_frame(scene, a)[0] + _frame(scene, a)[2])
    right_gap = _frame(scene, c)[0] - (_frame(scene, b)[0] + _frame(scene, b)[2])
    equal(left_gap, right_gap)


@then(parsers.parse('a dashed ghost shows "{name}" at {x:d}, {y:d}, and nothing has moved'))
def _ghost_at(scene, name, x, y):
    eventually(lambda: equal((_ghost(scene, name) or [None, None])[:2], [x, y]))
    assert not any(_moved(scene, n) for n in scene["ids"])


@then(parsers.parse("there is no arrange bar, and Format ▸ Arrange offers no aligning either (D2511)"))
def _no_bar(scene):
    ann = _lab(scene).ann
    page = ann.page
    equal(page.locator(BAR).count(), 0)
    page.click('.menus .title:text-is("Format")')
    ann.menu_item("Arrange").hover()
    entries = page.locator(".menus .drop [role=menuitem]").all_inner_texts()
    page.keyboard.press("Escape")
    arranging = [e for e in entries if re.match(r"\s*(Align|Distribute|Same |Stack|Dock|Fill|Stretch|Swap)", e)]
    equal(arranging, [])


@then("no object has moved, and I am told that Ben is working on it")
def _held_by_ben(scene):
    ann = _lab(scene).ann
    eventually(lambda: equal(" ".join(notices(ann)).lower(), "ben", within=True))
    assert not any(_moved(scene, name) for name in scene["ids"])
    equal(_new_entries(scene), [])


@then("the arrow keys move between its buttons, each with a name and its tooltip")
def _arrows_move(scene):
    page = _page(scene)
    seen = []
    for _ in range(8):
        page.keyboard.press("ArrowRight")
        active = page.evaluate(
            """bar => { const a = document.activeElement
                return a && a.closest(bar) ? [a.tagName, a.getAttribute('aria-label') || '', a.title || ''] : null }""",
            BAR,
        )
        assert active, "the focus left the bar"
        seen.append(active)
    buttons = [s for s in seen if s[0] == "BUTTON"]
    assert len(buttons) >= 6, seen
    assert all(name and tip for _, name, tip in buttons), seen
    assert len({name for _, name, _ in seen}) == len(seen), f"the focus did not move on each press: {seen}"


@then(parsers.parse('Enter on "{words}" aligns them'))
def _enter_aligns(scene, words):
    page = _page(scene)
    target = _button(scene, words)
    page.keyboard.press("Home")
    for _ in range(40):
        if target.evaluate("e => e === document.activeElement"):
            break
        page.keyboard.press("ArrowRight")
    else:
        raise AssertionError(f"the arrow keys never reached {words!r}")
    page.keyboard.press("Enter")
    chosen = set(_selected_ids(scene))
    names = [n for n in scene["ids"] if scene["ids"][n] in chosen]
    eventually(lambda: equal(len({_middle(scene, n) for n in names}), 1))


def _middle(scene: dict, name: str) -> int:
    """Where the middle line of ``name`` lies, in slide units, rounded down as the bar rounds it."""
    _, y, _, h = _frame(scene, name)
    return y + h // 2
