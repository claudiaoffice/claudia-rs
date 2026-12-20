"""One-device scenarios, rule "What Ana types is kept as she types it" (``doc/specs/p2p-cut/one-device.feature``,
Taiga #1057): a real device and the composes window of the web build, keys pressed one by one."""

from __future__ import annotations

from collections.abc import Callable

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from composes_window import ComposesWindow, kept_paragraphs, start_scenario_device, text_reads

Windows = Callable[[HarnessDevice], HarnessWindow]


def test_what_ana_types_is_in_the_text_when_she_opens_the_document_again(
    devices: HarnessDevices, windows: Windows
) -> None:
    ana = start_scenario_device(devices)
    window = ComposesWindow.create(windows(ana), "cut")
    window.type("Hello world")
    window.settle()
    window.close()
    again = ComposesWindow.open(windows(ana), window.doc)
    text_reads(ana, [again], ["Hello world"])


def test_what_ana_types_is_in_the_text_after_her_device_is_stopped_and_started_again(
    devices: HarnessDevices, windows: Windows
) -> None:
    ana = start_scenario_device(devices)
    window = ComposesWindow.create(windows(ana), "cut")
    window.type("Hello world")
    window.settle()
    window.close()
    assert ana.stop() == 0
    ana.start()
    again = ComposesWindow.open(windows(ana), window.doc)
    text_reads(ana, [again], ["Hello world"])


def test_letters_typed_and_deleted_again_leave_only_what_stays(devices: HarnessDevices, windows: Windows) -> None:
    ana = start_scenario_device(devices)
    window = ComposesWindow.create(windows(ana), "cut")
    window.type("teh")
    window.press("Backspace", 2)
    window.type("he")
    text_reads(ana, [window], ["the"])


def test_a_pause_longer_than_the_idle_time_changes_nothing_for_ana(devices: HarnessDevices, windows: Windows) -> None:
    ana = start_scenario_device(devices)
    window = ComposesWindow.create(windows(ana), "cut")
    window.type("Hello")
    # The idle time has passed once the device has made the session's step.
    text_reads(ana, [window], ["Hello"])
    window.type(" world")
    text_reads(ana, [window], ["Hello world"])
    assert not window.marks_held()
    assert kept_paragraphs(ana, window.doc) == ["Hello world"]
