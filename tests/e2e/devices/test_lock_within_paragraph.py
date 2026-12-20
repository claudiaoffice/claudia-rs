"""One-device scenarios, rule "The lock never reaches beyond the caret's paragraph"
(``doc/specs/p2p-cut/one-device.feature``, Taiga #1057): a real device, two composes windows of the web build on one
document, keys pressed one by one."""

from __future__ import annotations

from collections.abc import Callable

import pytest

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from composes_window import (
    SHOW_SECONDS,
    ComposesWindow,
    eventually,
    open_two_windows,
    start_scenario_device,
    text_reads,
)

Windows = Callable[[HarnessDevice], HarnessWindow]


@pytest.fixture
def ana(devices: HarnessDevices) -> HarnessDevice:
    """Ana's device, with the scenarios' lock settings."""
    return start_scenario_device(devices)


@pytest.fixture
def two(ana: HarnessDevice, windows: Windows) -> tuple[ComposesWindow, ComposesWindow]:
    """Ana's first and second window, with "Hello" and "world" written in two paragraphs in the first, and her second
    window's caret at the start of "world"."""
    first, second = open_two_windows(ana, windows)
    first.write("Hello", "world")
    text_reads(ana, [first, second], ["Hello", "world"])
    second.caret_at_start_of("world")
    return first, second


def type_there(first: ComposesWindow, second: ComposesWindow) -> None:
    """Ana has just typed " there" after "Hello" in her first window, and her second window marks the words she holds
    there, so that the idle time has not passed yet."""
    first.caret_after("Hello")
    first.type(" there")
    first.settle()
    eventually(lambda: second.marks_held_around("Hello there"), bool, "her second window marks", SHOW_SECONDS)


def test_the_end_of_one_paragraph_and_the_start_of_the_next_can_be_typed_in_at_once(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    type_there(first, second)
    second.type("big ")
    text_reads(ana, [first, second], ["Hello there", "big world"])


def test_backspace_at_the_start_of_a_paragraph_joins_it_to_one_whose_end_is_held_in_the_other_window(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    type_there(first, second)
    second.press("Backspace")
    text_reads(ana, [first, second], ["Hello thereworld"])
