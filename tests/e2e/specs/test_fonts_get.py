"""``claudiaoffice-log/specs/fonts/fonts-get.feature`` (E3.13 slice d): getting an open font a document asks for from a
font source, with one click. The steps of Get and Get all in Fonts… are in ``fonts_get_steps.py`` (d2), those of
Server settings ▸ Fonts and the Background in ``fonts_get_settings_steps.py`` (d3); the scenarios tagged ``@unit:``
are checked by the test files they name.

Every scenario starts a Studio server of its own, whose font sources are the test's: a got font would change the
Background of the next one."""

from __future__ import annotations

import contextlib
from collections.abc import Iterator

import pytest
from conftest import NOT_BUILT, SHOTS, World, looked_after, shot_name
from fonts_get_settings_steps import *  # noqa: F403 - the steps are fixtures, which pytest finds in this module
from fonts_get_settings_steps import SettingsPage, studio_server_running
from fonts_get_steps import *  # noqa: F403 - the steps are fixtures, which pytest finds in this module
from pytest_bdd import scenarios

scenarios("../../../claudiaoffice-log/specs/fonts/fonts-get.feature")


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
