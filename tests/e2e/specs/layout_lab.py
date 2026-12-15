"""The presentation the layout scenarios work on (E10.27, E10.5): Ann's, open in her browser, and her second
connection to it, over which a scenario is set up and read back in slide units, as any client reads it."""

from __future__ import annotations

import contextlib

from conftest import PASSWORD, World
from live import Session
from parse import with_pattern
from pytest_bdd import parsers
from websockets.sync.client import connect


@with_pattern(r'[^"]+')
def _between_quotes(text: str) -> str:
    return text


def quoted(step: str):
    """A step whose ``"{name:Q}"`` takes what lies between two quotes and no quote, so that a short step ("a slide on
    "Two lists"") does not also match a longer one that begins the same way."""
    return parsers.parse(step, extra_types={"Q": _between_quotes})


BAND = "[data-testid=layout-band]"
STRIP = "[data-testid=layout-strip]"
SLIDE_TABS = "[aria-label=slides] [role=tab]"
#: Where the placeholders of "Two lists" lie, in slide units: (x, y, w, h).
PLACES = {"Title": (80, 40, 1440, 140), "Left list": (80, 220, 700, 560), "Right list": (820, 220, 700, 560)}
#: A small GIF, 4 by 2 pixels: the logo.
LOGO = "R0lGODlhBAACAIAAAP8AAAAAACH5BAAAAAAALAAAAAAEAAIAAAIDhI8FADs="


class Lab:
    """Ann's presentation, open in her browser, and her second connection to it, over which the scenario is set up and
    read back."""

    def __init__(self, world: World):
        self.world = world
        self.ann = world.join("Ann", "creates")
        self.ann.create()
        self._stack = contextlib.ExitStack()
        url = f"{world.url.replace('http', 'ws', 1)}/api/creates/docs/{self.ann.document}/ws"
        self.wire = Session(self._stack.enter_context(connect(url, open_timeout=30)))
        self.wire.hello(user="ann", password=PASSWORD)
        self.layouts: dict[str, str] = {}  # by name
        self.placeholders: dict[str, str] = {}  # of the layout being set up, by purpose
        self.remembered: dict = {}

    def close(self) -> None:
        self._stack.close()

    # -- setting up
    def slides(self) -> list[str]:
        return [slide["id"] for slide in self.wire.ok("slides")]

    def layout(self, name: str, purpose: str = "", slides: int = 0, purposes=("Title", "Left list", "Right list")):
        """A layout of the presentation; ``slides`` slides follow it (the first ones, made if there are too few), and
        then its placeholders are added, so that each of those slides gets its boxes (D1544)."""
        layout = self.wire.ok("new_layout", copy_of="basic", name=name, purpose=purpose)["layout"]
        self.layouts[name] = layout
        while len(self.slides()) < slides:
            self.wire.ok("add_slide")
        for slide in self.slides()[:slides]:
            self.wire.ok("set_slide_layout", slide=slide, layout=layout)
        for purpose_of in purposes:
            self.placeholder(name, purpose_of)
        return layout

    def placeholder(self, layout: str, purpose: str, kind: str = "text") -> str:
        x, y, w, h = PLACES.get(purpose, (300, 300, 400, 200))
        made = self.wire.ok(
            "add_placeholder", layout=self.layouts[layout], kind=kind, purpose=purpose, x=x, y=y, w=w, h=h
        )
        self.placeholders[purpose] = made["object"]
        return made["object"]

    def logo(self, layout: str) -> str:
        made = self.wire.ok(
            "add_image",
            slide=self.layouts[layout],
            x=1400,
            y=780,
            w=160,
            h=80,
            data=LOGO,
            alt="logo",
            source_name="logo.gif",
        )
        return made["object"]

    def show_in_page(self, slide: int = 1) -> None:
        """Open the presentation again, as it is now, on slide ``slide``."""
        self.ann.reopen()
        self.ann.wait_until_open()
        self.ann.page.locator(SLIDE_TABS).nth(slide - 1).click()

    # -- reading back
    def layout_objects(self, layout: str) -> dict[str, dict]:
        return {o["id"]: o for o in self.wire.ok("layout", layout=self.layouts.get(layout, layout))["objects"]}

    def purposes(self, layout: str) -> set[str]:
        return {o["anchor"].get("purpose") for o in self.layout_objects(layout).values()} - {None}

    def boxes(self, placeholder: str) -> dict[str, dict]:
        """What each slide holds in the place of ``placeholder``, by slide."""
        return {
            slide: o
            for slide in self.slides()
            for o in self.wire.ok("slide", slide=slide)["objects"]
            if o["anchor"].get("bound_to_placeholder") == placeholder
        }

    def slide_objects(self, slide: str) -> dict[str, dict]:
        return {o["id"]: o for o in self.wire.ok("slide", slide=slide)["objects"]}

    def listed(self) -> list[dict]:
        return self.wire.ok("layouts")
