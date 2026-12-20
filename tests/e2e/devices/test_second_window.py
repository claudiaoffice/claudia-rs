"""One-device scenarios, rule "Ana's second window shows the words she holds in the first, and keeps out of them"
(``doc/specs/p2p-cut/one-device.feature``, Taiga #1057): a real device, two composes windows of the web build on one
document, keys pressed one by one.

A caret a scenario puts inside the held words of the other window is put there before those words are held: the
window draws its own caret inside a preview at the preview's start, so the arrow keys cannot find the place there."""

from __future__ import annotations

import time
from collections.abc import Callable

import pytest

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow
from composes_window import (
    IDLE_PASSED_SECONDS,
    IDLE_SECONDS,
    LONGEST_SECONDS,
    SHOW_SECONDS,
    TYPING_ELSEWHERE,
    ComposesWindow,
    eventually,
    open_two_windows,
    start_scenario_device,
    text_reads,
)

Windows = Callable[[HarnessDevice], HarnessWindow]
FOX = "The quick brown fox jumps over the lazy dog"
RED_FOX = "The quick brown red fox jumps over the lazy dog"
#: How soon after the window closes its lock is gone "at once": well within the half of the idle time left.
AT_ONCE_SECONDS = IDLE_SECONDS * 0.35
#: How long the note next to the caret may stay: "a few seconds".
NOTE_SECONDS = 10.0


@pytest.fixture
def ana(devices: HarnessDevices) -> HarnessDevice:
    """Ana's device, with the scenarios' lock settings."""
    return start_scenario_device(devices)


@pytest.fixture
def two(ana: HarnessDevice, windows: Windows) -> tuple[ComposesWindow, ComposesWindow]:
    """Ana's first and second window, with the fox sentence written in the first and kept by the device."""
    first, second = open_two_windows(ana, windows)
    first.write(FOX)
    text_reads(ana, [first, second], [FOX])
    return first, second


def type_red(first: ComposesWindow, second: ComposesWindow) -> None:
    """Ana has just typed " red" after "brown" in her first window: the device has every letter, and her second window
    marks the words she holds. A letter is sent once the one before it is answered (D3120), so a test that typed in
    the other window before then would race the letters still on their way, as the extended rule's scenario does."""
    first.caret_after("brown")
    first.type(" red")
    first.settle()
    eventually(second.marks_held, bool, "her second window marks held words", SHOW_SECONDS)


def test_the_second_window_marks_the_words_ana_holds_in_the_first_and_shows_them_as_she_types(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    first.caret_after("brown")
    first.type(" red")
    # Shown while the words are still held, so before the idle time has passed: the marks go when the session ends.
    eventually(
        lambda: (second.paragraphs(), second.marks_held_around("brown red")),
        lambda seen: seen == ([RED_FOX], True),
        "her second window shows the held words as she types",
        SHOW_SECONDS,
    )
    assert not first.marks_held()


def test_a_letter_typed_inside_the_words_held_in_the_other_window_never_appears_and_the_window_says_why(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    second.caret_after("quick")
    type_red(first, second)
    second.type("x")
    eventually(second.note, lambda note: note == TYPING_ELSEWHERE, "her second window's note", SHOW_SECONDS)
    assert second.paragraphs() == [RED_FOX]
    assert first.paragraphs() == [RED_FOX]
    eventually(second.note, lambda note: note == "", "the note goes after a few seconds", NOTE_SECONDS)
    text_reads(ana, [first, second], [RED_FOX])


def test_after_a_pause_longer_than_the_idle_time_the_second_window_may_type_there(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    second.caret_after("quick")
    type_red(first, second)
    eventually(second.marks_held, lambda held: not held, "her second window shows no mark", IDLE_PASSED_SECONDS)
    second.type("x")
    text_reads(ana, [first, second], ["The quickx brown red fox jumps over the lazy dog"])


def test_typing_outside_the_held_words_in_the_second_window_takes_the_lock_over(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    first.press("Enter")
    first.type("Far away")
    text_reads(ana, [first, second], [FOX, "Far away"])
    second.caret_after("away")
    type_red(first, second)
    second.type("!")
    eventually(
        lambda: (second.paragraphs(), first.marks_held_around("away!"), second.marks_held()),
        lambda seen: seen == ([RED_FOX, "Far away!"], True, False),
        "the lock went over to her second window",
        SHOW_SECONDS,
    )
    text_reads(ana, [first, second], [RED_FOX, "Far away!"])


def test_the_lock_moves_with_the_caret(two: tuple[ComposesWindow, ComposesWindow]) -> None:
    first, second = two
    type_red(first, second)
    first.caret_after("dog")
    first.type("s")
    eventually(
        lambda: (second.marks_held_around("dogs"), "brown" in "".join(text for text, _ in second.held())),
        lambda seen: seen == (True, False),
        "the lock moved to the end of the text",
        SHOW_SECONDS,
    )


def test_typing_on_past_the_longest_time_hands_the_lock_over_without_a_gap(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    second.caret_after("lazy")
    first.caret_after("dog")
    typed = ""
    began = time.monotonic()
    while time.monotonic() - began < LONGEST_SECONDS + IDLE_SECONDS:
        letter = "abcdefghijklmnopqrstuvwyz"[len(typed) % 25]
        first.type(letter)
        typed += letter
        if len(typed) == 1:
            eventually(second.marks_held, bool, "her second window marks held words", SHOW_SECONDS)
        assert second.marks_held(), f"her second window marked no held words after {time.monotonic() - began:.1f} s"
        second.type("x")
        first.window.page.wait_for_timeout(100)  # a person's pace
    first.settle()
    text_reads(ana, [first, second], [FOX + typed])


def test_closing_the_window_ana_types_in_keeps_her_text_and_ends_the_lock_at_once(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    second.caret_after("quick")
    type_red(first, second)
    # Closed half the idle time after her last letter, so that a lock ended by the idle time would go only about that
    # long after the close, and one ended by the close goes well before.
    first.window.page.wait_for_timeout(IDLE_SECONDS * 500)
    first.close()
    closed = time.monotonic()
    eventually(
        lambda: (second.paragraphs(), second.marks_held()),
        lambda seen: seen == ([RED_FOX], False),
        "her second window shows her text without a mark",
        SHOW_SECONDS,
    )
    assert time.monotonic() - closed < AT_ONCE_SECONDS, "the lock ended at once, not after the idle time"
    second.type("x")
    text_reads(ana, [second], ["The quickx brown red fox jumps over the lazy dog"])


def test_reloading_the_window_ana_types_in_keeps_her_text(
    ana: HarnessDevice, two: tuple[ComposesWindow, ComposesWindow]
) -> None:
    first, second = two
    type_red(first, second)
    first.reopen()
    text_reads(ana, [first, second], [RED_FOX])
