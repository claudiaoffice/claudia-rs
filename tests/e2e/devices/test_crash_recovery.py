"""Crash recovery on real ``claudia`` devices (Taiga #1045): a device killed while its window types in a lock session
makes the session's result when it starts again, before any window is served, and its claim is released, so that
the typed text shows on both devices and the next letter in the same words is made.

Lock entries do not travel between devices yet (Taiga #1060), so the other device never saw the claim: "released on
both" is seen on the killed device, which takes the next letter in the words its crashed opening held."""

from __future__ import annotations

import time
from collections.abc import Callable
from typing import Any

from claudia_devices import AGREE_SECONDS, DeviceFingerprint, HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from test_devices import GREETING, SEEDS
from test_window_socket import PARAGRAPH_BREAK, answer, hello, on_the_device


def char_after(paragraphs: list[dict[str, Any]], words: str) -> list[Any]:
    """The id of the last character of ``words``, which stand once in the first paragraph, as protocol 4 names it."""
    chunks = paragraphs[0]["chunks"]
    text = "".join(chunk["text"] for chunk in chunks)
    assert text.count(words) == 1, text
    at = text.index(words) + len(words) - 1
    for chunk in chunks:
        if at < len(chunk["text"]):
            return [chunk["series"], chunk["start"] + at]
        at -= len(chunk["text"])
    raise AssertionError(f"{words!r} is not in {text!r}")


def type_after(
    window: HarnessWindow, document: str, words: str | None, text: str, keep_open: bool = False
) -> dict[str, Any]:
    """Types ``text`` in ``document`` after ``words``, or at the head of the first paragraph for ``None``: the answer
    to the edit."""
    frames, _ = window.talk(document, [hello(), {"id": 2, "method": "paragraphs", "params": {}}])
    paragraphs = answer(frames, 2)["result"]["paragraphs"]
    after = paragraphs[0]["id"] if words is None else char_after(paragraphs, words)
    edit = {"id": 2, "method": "replace_text", "params": {"after": after, "text": text}}
    frames, _ = window.talk(document, [hello(), edit], keep_open=keep_open)
    return answer(frames, 2)


def text_of(fingerprint: DeviceFingerprint) -> str:
    """The document's one text, as main shows it, without its paragraph breaks; empty before its first step came."""
    texts = fingerprint.main["texts"]
    assert len(texts) <= 1, texts
    return "".join(str(text["text"]) for text in texts).replace(PARAGRAPH_BREAK, "")


def shown(devices: list[HarnessDevice], document: str) -> str:
    """The document's text, once every one of ``devices`` shows the same, without its paragraph breaks: read again
    until they do, failing after ``AGREE_SECONDS`` with what each shows. Only the text is compared, not all of main
    (``agree``): until lock entries travel (Taiga #1060), the device that recovered keeps its crashed opening's claim,
    which the other never got, so its recovered step is pending (released, made after the release) there only."""
    deadline = time.monotonic() + AGREE_SECONDS
    while True:
        texts = {text_of(device.fingerprint(document)) for device in devices}
        if len(texts) == 1 or time.monotonic() > deadline:
            assert len(texts) == 1, texts
            return texts.pop()
        time.sleep(0.05)


def test_a_device_killed_in_a_lock_session_shows_what_was_typed_on_both_devices_once_started_again(
    devices: HarnessDevices, windows: Callable[[HarnessDevice], HarnessWindow]
) -> None:
    (ana,) = devices.start(1, seeds=GREETING)
    window = windows(ana)
    on_the_device(window)
    frames, _ = window.talk("new", [hello(create=True)])
    document = answer(frames, 1)["result"]["doc"]
    assert "result" in type_after(window, document, None, "Hello world")
    # Ben gets the document from Ana: a document's file with no step in it, under its id (Taiga #1059).
    (ben,) = devices.start(1, seeds={document: SEEDS / "empty"})
    assert shown([ana, ben], document) == "Hello world"
    typed = type_after(window, document, "Hello", " red", keep_open=True)
    assert "result" in typed, typed
    # Killed with its window open, in the lock session: what was typed is only in the saved session.
    ana.kill()
    ana.start()
    assert shown([ana, ben], document) == "Hello red world"
    # The crashed opening's claim is released: the next letter in its words is made, not refused as locked.
    window = windows(ana)
    on_the_device(window)
    typed = type_after(window, document, "red", "dish")
    assert "result" in typed, typed
