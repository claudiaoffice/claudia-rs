"""One-device scenario, rule "When both windows type at the same place at the same moment, the device keeps one"
(``doc/specs/p2p-cut/one-device.feature``, ``@extended``, Taiga #1057): a real device, two composes windows of the web
build on one document, a letter pressed in each before either window knows of the other's lock."""

from __future__ import annotations

from collections.abc import Callable

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from composes_window import (
    SHOW_SECONDS,
    TYPING_ELSEWHERE,
    eventually,
    open_two_windows,
    start_scenario_device,
    text_reads,
)

Windows = Callable[[HarnessDevice], HarnessWindow]


def test_the_letter_that_reaches_the_device_first_stays_the_other_vanishes_with_the_note(
    devices: HarnessDevices, windows: Windows
) -> None:
    ana = start_scenario_device(devices)
    first, second = open_two_windows(ana, windows)
    first.write("Hello world")
    text_reads(ana, [first, second], ["Hello world"])
    first.caret_after("Hello")
    second.caret_after("Hello")
    first.type("a")
    second.type("b")
    notes = eventually(
        lambda: (first.note(), second.note()),
        lambda seen: TYPING_ELSEWHERE in seen,
        "the window whose letter vanished says why",
        SHOW_SECONDS,
    )
    kept = "b" if notes[0] == TYPING_ELSEWHERE else "a"
    assert notes == ((TYPING_ELSEWHERE, "") if kept == "b" else ("", TYPING_ELSEWHERE)), notes
    text_reads(ana, [first, second], [f"Hello{kept} world"])
