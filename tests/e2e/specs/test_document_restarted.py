"""The steps of ``claudiaoffice-log/specs/server/document-restarted.feature`` (E3.15 S4, #708, D1886): a composes server
whose documents run in processes of their own, and one real browser. The document's process is killed from outside,
as a crash would end it; the window is closed with 4512 and connects again by itself.
"""

from __future__ import annotations

import os
import signal
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest
from conftest import World, eventually, looked_after
from live import server
from pytest_bdd import given, parsers, scenarios, then, when
from test_greeting import BUILT, NOT_BUILT

scenarios("../../../claudiaoffice-log/specs/server/document-restarted.feature")


@pytest.fixture(scope="module")
def processes_stack() -> Iterator[tuple[str, int]]:
    """One composes server whose documents run in processes of their own: its address and its process id."""
    if NOT_BUILT:
        pytest.skip(NOT_BUILT)
    with (
        tempfile.TemporaryDirectory(prefix="claudia-specs-") as folder,
        server(
            Path(folder), "--model", "claudia_composes:TextModel", "--document-processes", "--web", str(BUILT)
        ) as running,
    ):
        yield running.url, running.process.pid


@pytest.fixture
def world(browser, processes_stack, request) -> Iterator[World]:
    yield from looked_after(World(browser, processes_stack[0]), request)


def document_processes(server_pid: int) -> list[int]:
    """The document processes of the server: the children of its forkserver (``document_process``), the one child of
    the server that forks them."""
    children = _children()
    forkservers = [pid for pid in children.get(server_pid, []) if "forkserver" in _command(pid)]
    return [pid for forkserver in forkservers for pid in children.get(forkserver, [])]


def _children() -> dict[int, list[int]]:
    found: dict[int, list[int]] = {}
    for entry in Path("/proc").iterdir():
        if entry.name.isdigit():
            try:
                parent = int((entry / "stat").read_text().rsplit(")", 1)[1].split()[1])
            except (OSError, IndexError, ValueError):
                continue
            found.setdefault(parent, []).append(int(entry.name))
    return found


def _command(pid: int) -> str:
    try:
        return (Path("/proc") / str(pid) / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")
    except OSError:
        return ""


@given(parsers.parse('a new composes document "{name}" in which I am Ann, an owner'))
def _new_document(world, name):  # noqa: ARG001 - every scenario gets a document of its own
    world.join("Ann").create()


@given(parsers.parse('I have written "{text}" and it is saved'))
def _written_saved(world, text):
    page = world.ann.page
    page.click("[data-testid=text]")
    page.keyboard.type(text)
    page.wait_for_selector("[data-testid=text] [data-overlay]", state="detached")


@when("the document's process on the server dies")
def _dies(world, processes_stack):
    world.sockets_since = []  # the connections the page opens from now on
    world.ann.page.on("websocket", lambda socket: world.sockets_since.append(socket))
    (pid,) = document_processes(processes_stack[1])  # one document is open
    os.kill(pid, signal.SIGSEGV)


@then("I am told that the document was restarted")
def _told(world):
    ann = world.ann
    eventually(lambda: _said(ann.notices(), "restarted on the server"), page=ann.page)


@then(parsers.parse('the window connects again by itself and shows "{kept}"'))
def _again(world, kept):
    ann = world.ann
    eventually(lambda: _reconnected(world.sockets_since), page=ann.page)
    ann.wait_until_open()
    eventually(lambda: _shows(ann.paragraphs(), kept), page=ann.page)


def _said(notices: list[str], words: str) -> None:
    assert any(words in notice for notice in notices), notices


def _reconnected(sockets: list) -> None:
    assert sockets, "the page did not connect again"


def _shows(paragraphs: list[str], kept: str) -> None:
    assert paragraphs == [kept], paragraphs
