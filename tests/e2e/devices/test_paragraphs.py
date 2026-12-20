"""One-device scenarios, rule "Enter makes a paragraph, Backspace and Delete join two"
(``doc/specs/p2p-cut/one-device.feature``, Taiga #1057): a real device and the composes window of the web build, keys
pressed one by one."""

from __future__ import annotations

from collections.abc import Callable

import pytest

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from composes_window import ComposesWindow, start_scenario_device, text_reads

Windows = Callable[[HarnessDevice], HarnessWindow]


@pytest.fixture
def ana(devices: HarnessDevices) -> HarnessDevice:
    """Ana's device, with the scenarios' lock settings."""
    return start_scenario_device(devices)


@pytest.fixture
def window(ana: HarnessDevice, windows: Windows) -> ComposesWindow:
    """Ana's window on a new composes document "cut"."""
    return ComposesWindow.create(windows(ana), "cut")


def test_enter_in_the_middle_of_a_paragraph_splits_it(ana: HarnessDevice, window: ComposesWindow) -> None:
    window.write("Hello world")
    window.caret_after("Hello")
    window.press("Enter")
    text_reads(ana, [window], ["Hello", " world"])
    assert window.caret() == (1, 0)


def test_enter_at_the_start_of_a_paragraph_puts_an_empty_paragraph_above_it(
    ana: HarnessDevice, window: ComposesWindow
) -> None:
    window.write("Hello")
    window.caret_at_start_of("Hello")
    window.press("Enter")
    text_reads(ana, [window], ["", "Hello"])
    assert window.caret() == (1, 0)


def test_backspace_at_the_start_of_a_paragraph_joins_it_to_the_one_above(
    ana: HarnessDevice, window: ComposesWindow
) -> None:
    window.write("Hello", "world")
    window.caret_at_start_of("world")
    window.press("Backspace")
    text_reads(ana, [window], ["Helloworld"])
    assert window.caret() == (0, len("Hello"))


def test_backspace_at_the_start_of_the_first_paragraph_does_nothing(ana: HarnessDevice, window: ComposesWindow) -> None:
    window.write("Hello", "world")
    window.caret_at_start_of("Hello")
    window.press("Backspace")
    text_reads(ana, [window], ["Hello", "world"])
    assert window.caret() == (0, 0)


def test_delete_at_the_end_of_a_paragraph_joins_the_next_one_to_it(ana: HarnessDevice, window: ComposesWindow) -> None:
    window.write("Hello", "world")
    window.caret_after("Hello")
    window.press("Delete")
    text_reads(ana, [window], ["Helloworld"])


def test_typing_over_a_selection_across_two_paragraphs_replaces_it(ana: HarnessDevice, window: ComposesWindow) -> None:
    window.write("One two", "three four")
    window.select("two", "three")
    window.type("and")
    text_reads(ana, [window], ["One and four"])
