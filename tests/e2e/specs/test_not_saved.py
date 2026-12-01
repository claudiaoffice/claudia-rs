"""The steps of ``claudiaoffice-log/specs/document-file/not-saved.feature`` (PERF-02, D2013): a composes server whose
disk fails when the test says so (``tests/e2e/disk/sitecustomize.py``), and one real browser.

The last step is the Playwright check of the apps' new close code (4507): the window connects again by itself.
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import World, eventually, looked_after
from live import server
from pytest_bdd import given, parsers, scenarios, then, when
from test_greeting import BUILT, NOT_BUILT

scenarios("../../../claudiaoffice-log/specs/document-file/not-saved.feature")

DISK = Path(__file__).resolve().parent.parent / "disk"


@pytest.fixture(scope="module")
def orders(tmp_path_factory) -> Path:
    """The file that tells the server's disk what to do next."""
    return tmp_path_factory.mktemp("disk") / "orders"


@pytest.fixture(scope="module")
def failing_stack(orders: Path) -> Iterator[str]:
    """One composes server whose disk does what ``orders`` says."""
    if NOT_BUILT:
        pytest.skip(NOT_BUILT)
    path = os.pathsep.join(p for p in (str(DISK), os.environ.get("PYTHONPATH", "")) if p)
    with (
        tempfile.TemporaryDirectory(prefix="claudia-specs-") as folder,
        server(
            Path(folder),
            "--model",
            "claudia_composes:TextModel",
            "--web",
            str(BUILT),
            env={"PYTHONPATH": path, "CLAUDIA_E2E_DISK": str(orders)},
        ) as running,
    ):
        yield running.url


@pytest.fixture
def world(browser, failing_stack, request) -> Iterator[World]:
    yield from looked_after(World(browser, failing_stack), request)


def saved(page) -> None:
    """Wait until what was typed is in the document: no unsent words are drawn over the text."""
    page.wait_for_selector("[data-testid=text] [data-overlay]", state="detached")
    page.wait_for_timeout(300)


@given(parsers.parse('a new composes document "{name}" in which I am Ann, an owner'))
def _new_document(world, name):  # noqa: ARG001 - every scenario gets a document of its own
    world.join("Ann").create()


@given(parsers.parse('I have written "{text}" and it is saved'))
def _written_saved(world, text):
    page = world.ann.page
    page.click("[data-testid=text]")
    page.keyboard.type(text)
    saved(page)


@when("the server cannot write my next words to its disk")
def _disk_fails(world, orders):
    world.sockets_since = []  # the connections the page opens from now on
    world.ann.page.on("websocket", lambda socket: world.sockets_since.append(socket))
    orders.write_text("fail journal", encoding="utf-8")


@when(parsers.parse('I type "{text}"'))
def _type(world, text):
    world.ann.page.keyboard.type(text)


@then("I am told that my last edit was not saved")
def _told(world):
    ann = world.ann
    eventually(lambda: _said(ann.notices(), "was not saved"), page=ann.page)


@then(parsers.parse('the window connects again by itself and shows "{kept}" without "{lost}"'))
def _again(world, kept, lost):
    ann = world.ann
    eventually(lambda: _reconnected(world.sockets_since), page=ann.page)
    ann.wait_until_open()
    eventually(lambda: _shows(ann.paragraphs(), kept, lost), page=ann.page)


def _said(notices: list[str], words: str) -> None:
    assert any(words in notice for notice in notices), notices


def _reconnected(sockets: list) -> None:
    assert sockets, "the page did not connect again"


def _shows(paragraphs: list[str], kept: str, lost: str) -> None:
    assert paragraphs == [kept] and lost.strip() not in " ".join(paragraphs), paragraphs
