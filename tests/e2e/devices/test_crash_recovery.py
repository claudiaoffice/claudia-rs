"""Crash recovery on real ``claudia`` devices (D3074, D3095): a device killed while its window types in a lock session
makes the session's result when it starts again, before any window is served, and its claim is released, so that
the typed text shows on both devices and the next letter in the same words is made.

Lock entries do not travel between devices yet, so the other device never saw the claim: the release is seen on the
killed device, which takes the next letter in the words its crashed opening held."""

from __future__ import annotations

import shutil
import time
from collections.abc import Callable
from typing import Any

from claudia_devices import AGREE_SECONDS, DeviceFingerprint, HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow, answer, hello
from test_devices import GREETING, GREETING_ID
from test_window_socket import PARAGRAPH_BREAK

#: Ana's settings: a lock session ends only when its window closes or the device stops, within the test.
LONG_IDLE = "format = 1\n[locks]\nidle = 600\nlongest = 600\n"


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
    (``agree``): until lock entries travel between devices, the device that recovered holds its crashed opening's claim
    and its release, which the other never got. Its fingerprint then lists the recovered step among main's pending
    steps, made after the release, though both show the same text."""
    deadline = time.monotonic() + AGREE_SECONDS
    while True:
        texts = {text_of(device.fingerprint(document)) for device in devices}
        if len(texts) == 1 or time.monotonic() > deadline:
            assert len(texts) == 1, texts
            return texts.pop()
        time.sleep(0.05)


def test_a_device_killed_in_a_lock_session_shows_what_was_typed_on_both_devices_once_started_again(
    devices: HarnessDevices,
    windows: Callable[[HarnessDevice], HarnessWindow],
    sign_in: Callable[[HarnessDevice, str], None],
) -> None:
    (ana,) = devices.make(1)
    # A long idle time, so that her session is still live when she is killed, however slow the machine.
    ana.data.mkdir(parents=True, exist_ok=True)
    (ana.data / "settings.toml").write_text(LONG_IDLE)
    ana.seed(GREETING_ID, GREETING[GREETING_ID])
    ana.start()
    window = windows(ana)
    window.load_no_web_build()
    frames, _ = window.talk("new", [hello(create=True)])
    document = answer(frames, 1)["result"]["doc"]
    assert "result" in type_after(window, document, None, "Hello world")
    # Ben gets a copy of Ana's file, and what she types after that over the connection.
    (ben,) = devices.make(1)
    (file,) = (path for path in ana.working_folder.glob("*.claudia") if path.stem != GREETING_ID)
    ben.working_folder.mkdir(parents=True)
    shutil.copy(file, ben.working_folder)
    ben.connect_to(ana)
    ben.start()
    sign_in(ben, document)
    assert shown([ana, ben], document) == "Hello world"
    typed = type_after(window, document, "Hello", " red", keep_open=True)
    assert "result" in typed, typed
    # Killed with its window open, in the lock session: what was typed is only in the saved session, so Ben has not
    # got it yet.
    assert shown([ana, ben], document) == "Hello world", "the session is live"
    ana.kill()
    ana.start()
    # What she typed waits until she signs in (D3188).
    window = windows(ana)
    window.load_no_web_build()
    frames, _ = window.talk(document, [hello()])
    assert "result" in answer(frames, 1), frames
    assert shown([ana, ben], document) == "Hello red world"
    # The crashed opening's claim is released: the next letter in its words is made, not refused as locked.
    typed = type_after(window, document, "red", "dish")
    assert "result" in typed, typed
