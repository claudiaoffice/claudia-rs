"""A window's WebSocket on a real ``claudia`` device (Taiga #1042): a browser creates a document, reads its text,
types and looks over protocol 4, and the device keeps what was typed once the window closes."""

from __future__ import annotations

import time
from collections.abc import Callable
from typing import Any

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from test_devices import GREETING, GREETING_ID, visible_text

#: The paragraph break (D3045).
PARAGRAPH_BREAK = "\u2029"
#: How long the device may take to make the step of a session its window closed.
STEP_SECONDS = 10

#: The password of every user of the tests, as in ``harness/signing-in.ts``.
PASSWORD = "Thesis-2027"


def hello(**more: Any) -> dict[str, Any]:
    """Protocol 4's hello, request 1: how every test in Python signs in (E18.14)."""
    return {"id": 1, "method": "hello", "params": {"protocol": 4, "user": "someone", "password": PASSWORD, **more}}


def answer(frames: list[dict[str, Any]], request: int) -> dict[str, Any]:
    """The answer to ``request`` among ``frames``."""
    (found,) = [frame for frame in frames if frame.get("id") == request and "ok" in frame]
    return found


def test_a_browser_window_creates_a_document_types_in_it_and_its_text_stays(
    devices: HarnessDevices, windows: Callable[[HarnessDevice], HarnessWindow]
) -> None:
    (ana,) = devices.start(1, seeds=GREETING)
    window = windows(ana)
    on_the_device(window)
    frames, _ = window.talk("new", [hello(create=True, name="Letter"), {"id": 2, "method": "paragraphs", "params": {}}])
    welcome = answer(frames, 1)["result"]
    assert (welcome["app"], welcome["created"]) == ("composes", True), window.said()
    # The names typed creating it (D3097, D3098), not the device's.
    assert (welcome["user"], welcome["name"]) == ("someone", "Letter")
    document = welcome["doc"]
    (paragraph,) = answer(frames, 2)["result"]["paragraphs"]
    assert paragraph["chunks"] == []
    frames, code = window.talk(
        document,
        [
            hello(),
            {"id": 2, "method": "replace_text", "params": {"after": paragraph["id"], "text": "Hi"}},
            {"id": 3, "method": "look", "params": {"at": ["~1", 1]}},
            {"id": 4, "method": "ping", "params": {}},
            {"id": 5, "method": "undo", "params": {}},
        ],
    )
    text = next(frame for frame in frames if frame.get("event") == "text")
    assert text["data"]["cause"] == 2
    assert frames.index(text) < frames.index(answer(frames, 2)), "events before the answer"
    assert answer(frames, 2)["result"]["cursor"] == ["~1", 2]
    assert answer(frames, 3)["result"] == {}
    assert answer(frames, 4)["result"]["branch"] == "main"
    assert answer(frames, 5)["error"]["code"] == "not_in_this_build"
    assert code == 1000
    # Closing the window ends its session at once: its step is made (D3120).
    deadline = time.monotonic() + STEP_SECONDS
    while shown(ana, document) != "Hi" and time.monotonic() < deadline:
        time.sleep(0.1)
    assert shown(ana, document) == "Hi"


def on_the_device(window: HarnessWindow) -> None:
    """Loads a page of the window's device that needs no web build: the seed's fingerprint (with --debug)."""
    assert window.load(f"/debug/documents/{GREETING_ID}/fingerprint") == 200


def shown(device: HarnessDevice, document: str) -> str:
    """The document's text as main shows it, without its paragraph breaks."""
    return visible_text(device.fingerprint(document)).replace(PARAGRAPH_BREAK, "")


def test_a_hello_of_another_protocol_is_closed_with_4426(
    devices: HarnessDevices, windows: Callable[[HarnessDevice], HarnessWindow]
) -> None:
    (ana,) = devices.start(1, seeds=GREETING)
    window = windows(ana)
    on_the_device(window)
    frames, code = window.talk(GREETING_ID, [{"id": 1, "method": "hello", "params": {"protocol": 3}}])
    assert answer(frames, 1)["error"]["code"] == "unsupported_protocol"
    assert code == 4426
