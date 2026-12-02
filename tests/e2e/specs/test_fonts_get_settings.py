"""The Server settings ▸ Fonts scenarios of ``claudiaoffice-log/specs/fonts/fonts-get.feature`` (E3.13 slice d, d3),
bound one at a time while d1 and d2 are being built; the whole file is bound with ``scenarios(...)`` once they are.
The steps are in ``fonts_get_settings_steps.py``. Every scenario starts a Studio server of its own: a got font would
change the Background of the next one."""

from __future__ import annotations

import contextlib
from collections.abc import Iterator

import pytest
from conftest import NOT_BUILT, SHOTS, World, looked_after, shot_name
from fonts_get_settings_steps import *  # noqa: F403 - the steps are fixtures, which pytest finds in this module
from fonts_get_settings_steps import SettingsPage, studio_server_running
from pytest_bdd import scenario

FEATURE = "../../../claudiaoffice-log/specs/fonts/fonts-get.feature"


@pytest.fixture
def world(browser, request) -> Iterator[World]:
    if NOT_BUILT:
        pytest.skip(NOT_BUILT)
    with studio_server_running() as running:
        made = World(browser, running.url)
        made.fonts_server = running  # type: ignore[attr-defined]
        made.settings_page = page = SettingsPage(browser, running.url)  # type: ignore[attr-defined]
        try:
            yield from looked_after(made, request)
        finally:
            SHOTS.mkdir(parents=True, exist_ok=True)
            with contextlib.suppress(Exception):
                page.page.screenshot(path=str(SHOTS / f"{shot_name(request.node.name)}-settings.png"))
            errors = list(page.errors)
            page.close()
        assert not errors, "the settings page reported errors:\n" + "\n".join(errors)


@scenario(FEATURE, "The administrator switches getting off, and the Get buttons go")
def test_switching_getting_off():
    """d3 builds the settings half; the Get buttons that go are d2's."""


@scenario(FEATURE, "The settings page shows the space got fonts take")
def test_the_space_got_fonts_take():
    pass


@scenario(FEATURE, "The administrator changes the limit")
def test_changing_the_limit():
    pass


@scenario(FEATURE, "Removing a got collection deletes it for real, and says so first")
def test_removing_a_got_collection():
    pass
