"""The composes window of the web build on a real ``claudia`` device, driven as a person drives it (Taiga #1057): opened
or created through the start page, keys pressed one by one, the caret moved with the arrow keys, and what the window
draws read back: its paragraphs, the words it marks as held, and the note next to its caret.

It reads the window by the ``data-testid`` attributes of ``DeviceTextView.vue`` and ``DeviceComposesWindow.vue``, never
by the looks, so that a change of style does not break it. The text view takes key presses only (its BITV note says
why), so every letter is pressed, not inserted.
"""

from __future__ import annotations

import json
import time
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any, TypeVar

from playwright.sync_api import Locator, Page, WebSocket

from claudia_devices import HarnessDevice, HarnessDevices, web_build
from claudia_windows import HarnessWindow

#: The scenarios' lock settings (one-device.feature's background): 3 words on each side of the caret, released after
#: 2 seconds without typing, handed over after at most 10 seconds.
IDLE_SECONDS = 2
LONGEST_SECONDS = 10
RADIUS_WORDS = 3
SCENARIO_SETTINGS = (
    f"format = 1\n[locks]\nidle = {IDLE_SECONDS}\nlongest = {LONGEST_SECONDS}\nradius = {RADIUS_WORDS}\n"
)
#: How long a window or the device may take to show what a test waits for, when no lock time is involved.
SHOW_SECONDS = 10.0
#: How many reads in a row, 25 ms apart, find no request of a window waiting before it counts as settled.
QUIET_READS = 4
#: How long a test waits for the idle time to pass and the device to make the session's step.
IDLE_PASSED_SECONDS = IDLE_SECONDS + SHOW_SECONDS
#: The note a window shows next to its caret when a letter is refused in words its other window holds.
TYPING_ELSEWHERE = "You are typing here in another window"
#: What a window says of words the device's other window holds (D3134).
HELD_IN_ANOTHER_WINDOW = "Held by her in another window"
#: The paragraph break (D3045), which starts every paragraph of a text.
PARAGRAPH_BREAK = "\u2029"
#: The password the start page asks for; a device of the cut checks none.
PASSWORD = "Cut-2026"

#: The paragraphs a window draws, each as the text of its pieces, without carets and their names.
DRAWN_PARAGRAPHS = """
(box) => [...box.querySelectorAll('[data-testid=device-paragraph]')].map(
  (p) => [...p.querySelectorAll('span[data-at]')].map((piece) => piece.textContent).join(''))
"""
#: Where the window's own caret is drawn: its paragraph and the characters before it there.
DRAWN_CARET = """
(box) => {
  const paragraphs = [...box.querySelectorAll('[data-testid=device-paragraph]')]
  for (const [index, p] of paragraphs.entries()) {
    let before = 0
    for (const piece of p.querySelectorAll('span[data-at], [data-testid=device-caret]')) {
      if (piece.dataset.testid === 'device-caret') return [index, before]
      before += piece.textContent.length
    }
  }
  return null
}
"""
#: The words a window marks as held, each paragraph's held pieces joined, with what each piece says of its holder.
DRAWN_HELD = """
(box) => [...box.querySelectorAll('[data-testid=device-paragraph]')].map((p) => {
  const held = [...p.querySelectorAll('[data-testid=device-held]')]
  return { text: held.map((piece) => piece.textContent).join(''), says: [...new Set(held.map((piece) => piece.title))] }
})
"""

Shown = TypeVar("Shown")


def eventually(read: Callable[[], Shown], wanted: Callable[[Shown], bool], what: str, seconds: float) -> Shown:
    """``read()`` once ``wanted`` holds for it, read again every 50 ms; fails after ``seconds`` with what it read
    last. A window and a device show things a moment after they are done, so a test waits for them, never sleeps."""
    deadline = time.monotonic() + seconds
    while True:
        seen = read()
        if wanted(seen):
            return seen
        if time.monotonic() > deadline:
            raise AssertionError(f"{what}: still {seen!r} after {seconds} s")
        time.sleep(0.05)


def start_scenario_device(devices: HarnessDevices) -> HarnessDevice:
    """Ana's device with the scenarios' lock settings, serving the web build, started."""
    (ana,) = devices.make(1)
    ana.data.mkdir(parents=True, exist_ok=True)
    (ana.data / "settings.toml").write_text(SCENARIO_SETTINGS)
    ana.web = web_build()
    ana.start()
    return ana


def kept_paragraphs(device: HarnessDevice, doc: str) -> list[str]:
    """The paragraphs of ``doc`` as the device keeps them on main, from its fingerprint: what was typed once its lock
    session has ended, not what a live session holds."""
    texts = device.fingerprint(doc).main["texts"]
    assert len(texts) <= 1, texts
    text = "".join(str(each["text"]) for each in texts)
    return text.split(PARAGRAPH_BREAK)[1:]


def text_reads(device: HarnessDevice, windows: list[ComposesWindow], paragraphs: list[str]) -> None:
    """Every one of ``windows`` draws ``paragraphs``, and the device keeps them: once the idle time has passed, as a
    lock session's step is made when it ends (D3120)."""
    for window in windows:
        eventually(window.paragraphs, lambda drawn: drawn == paragraphs, f"{window.name} draws", SHOW_SECONDS)
    doc = windows[0].doc
    eventually(
        lambda: kept_paragraphs(device, doc), lambda kept: kept == paragraphs, "the device keeps", IDLE_PASSED_SECONDS
    )


def _sign_in(window: HarnessWindow, doc: str) -> None:
    """Fills the start page's form for ``doc`` as the device's author."""
    page = window.page
    page.fill("input[name=document]", doc)
    page.fill("input[name=user]", window.device.author)
    page.fill("input[name=password]", PASSWORD)


def _wait_for_text(window: HarnessWindow) -> None:
    """Waits until the window has opened its document and loaded its text."""
    window.page.wait_for_selector("[data-testid=device-text][aria-busy=false]", timeout=SHOW_SECONDS * 1000)


class AnsweredRequests:
    """The requests a page sends over its document's window sockets, and which of them the device has answered, per
    socket, from the moment this is made; and the requests a socket closed with no answer, which were lost."""

    def __init__(self, page: Page) -> None:
        self.unanswered: dict[WebSocket, set[int]] = {}
        self.lost: list[int] = []
        page.on("websocket", self._follow)

    def _follow(self, socket: WebSocket) -> None:
        if not socket.url.endswith("/ws"):
            return
        waiting: set[int] = set()
        self.unanswered[socket] = waiting
        socket.on("framesent", lambda frame: self._sent(waiting, frame))
        socket.on("framereceived", lambda frame: self._received(waiting, frame))
        socket.on("close", lambda _: self._closed(socket))

    @staticmethod
    def _sent(waiting: set[int], frame: str | bytes) -> None:
        request = json.loads(frame)
        if "id" in request:
            waiting.add(request["id"])

    @staticmethod
    def _received(waiting: set[int], frame: str | bytes) -> None:
        answer = json.loads(frame)
        if "ok" in answer:
            waiting.discard(answer.get("id"))

    def _closed(self, socket: WebSocket) -> None:
        self.lost += sorted(self.unanswered.pop(socket))

    def count(self) -> int:
        """How many requests of the open sockets wait for their answer."""
        return sum(len(waiting) for waiting in self.unanswered.values())


def open_two_windows(
    device: HarnessDevice, windows: Callable[[HarnessDevice], HarnessWindow]
) -> tuple[ComposesWindow, ComposesWindow]:
    """Ana's first window on a new composes document "cut", and her second window on it."""
    first = ComposesWindow.create(windows(device), "cut", "her first window")
    second = ComposesWindow.open(windows(device), first.doc, "her second window")
    return first, second


@dataclass
class ComposesWindow:
    """One composes window on a device, with its document open."""

    window: HarnessWindow
    requests: AnsweredRequests
    doc: str
    #: The window, as a failing test names it.
    name: str

    @classmethod
    def create(cls, window: HarnessWindow, name: str, label: str = "her window") -> ComposesWindow:
        """Creates a composes document through the start page, as ``name`` asks, and returns its window. The device
        names the document by the id of its creating step, not by ``name`` (D3074)."""
        requests = AnsweredRequests(window.page)
        window.load("/?app=composes")
        _sign_in(window, name)
        window.page.get_by_role("button", name="Create document").click()
        _wait_for_text(window)
        return cls(window, requests, window.page.locator("h1").inner_text(), label)

    @classmethod
    def open(cls, window: HarnessWindow, doc: str, label: str = "her window") -> ComposesWindow:
        """Opens the document ``doc`` through the start page and returns its window."""
        opened = cls(window, AnsweredRequests(window.page), doc, label)
        opened._open()
        return opened

    def _open(self) -> None:
        self.window.load(f"/?app=composes&doc={self.doc}")
        _sign_in(self.window, self.doc)
        self.window.page.get_by_role("button", name="Open", exact=True).click()
        _wait_for_text(self.window)

    def reopen(self) -> None:
        """Reloads the page, as a person reloads the window, and opens the document again from the start page."""
        self.window.page.reload()
        self._open()

    def settle(self) -> None:
        """Waits until the device has answered every request the window sent, as it has a moment after a person stops
        typing: a key press is drawn at once, but sent only once the edit before it is answered (D3120). The next edit
        goes out a moment after the answer before it comes, so no request may wait on several reads in a row. Fails
        when a socket closed with requests unanswered."""
        page, requests = self.window.page, self.requests
        quiet = [0]

        def reads_quiet() -> int:
            page.wait_for_timeout(25)  # Playwright's synchronous API takes in the page's events only within its calls
            quiet[0] = quiet[0] + 1 if requests.count() == 0 else 0
            return quiet[0]

        eventually(reads_quiet, lambda reads: reads >= QUIET_READS, f"{self.name}'s requests answered", SHOW_SECONDS)
        assert not requests.lost, f"{self.name}'s socket closed before the device answered requests {requests.lost}"

    def close(self) -> None:
        """Closes the window, as a person closes its tab."""
        self.window.page.close()

    def type(self, text: str) -> None:
        """Presses the key of each letter of ``text``, one after the other."""
        for letter in text:
            self.window.page.keyboard.press(letter)

    def press(self, key: str, times: int = 1) -> None:
        """Presses ``key`` (``Enter``, ``Backspace``, ``Delete``, ``ArrowLeft`` …) ``times`` times."""
        for _ in range(times):
            self.window.page.keyboard.press(key)

    def paragraphs(self) -> list[str]:
        """The paragraphs the window draws now, each as its text."""
        drawn: list[str] = self._box().evaluate(DRAWN_PARAGRAPHS)
        return drawn

    def caret(self) -> tuple[int, int] | None:
        """Where the window draws its own caret: its paragraph and the characters before it there."""
        drawn: list[int] | None = self._box().evaluate(DRAWN_CARET)
        return None if drawn is None else (drawn[0], drawn[1])

    def held(self) -> list[tuple[str, list[str]]]:
        """The words the window marks as held, per paragraph, with what the marks say of who holds them."""
        drawn: list[dict[str, Any]] = self._box().evaluate(DRAWN_HELD)
        return [(each["text"], each["says"]) for each in drawn]

    def marks_held_around(self, words: str) -> bool:
        """Whether the window marks words around ``words`` as held by Ana in another window, and nothing else."""
        return any(words in text and says == [HELD_IN_ANOTHER_WINDOW] for text, says in self.held())

    def marks_held(self) -> bool:
        """Whether the window marks any words as held."""
        return any(text for text, _ in self.held())

    def note(self) -> str:
        """The note the window shows next to its caret, empty when there is none."""
        return self.window.page.get_by_test_id("device-text-note").inner_text().strip()

    def caret_after(self, words: str) -> None:
        """Moves the caret right after ``words``, which stand once in the text, with the arrow keys."""
        paragraph, at = self._place_of(words)
        self._move_caret_to((paragraph, at + len(words)))

    def caret_at_start_of(self, words: str) -> None:
        """Moves the caret right before ``words``, which stand once in the text, with the arrow keys."""
        self._move_caret_to(self._place_of(words))

    def select(self, start_of: str, end_of: str) -> None:
        """Selects from the start of ``start_of`` to the end of ``end_of``, each once in the text, with Shift and the
        arrow keys."""
        start, end = self._place_of(start_of), self._place_of(end_of)
        end = (end[0], end[1] + len(end_of))
        self._move_caret_to(start)
        paragraphs = self.paragraphs()
        # Each paragraph break between the two ends is one step of the caret.
        steps = sum(len(p) + 1 for p in paragraphs[start[0] : end[0]]) - start[1] + end[1]
        self.press("Shift+ArrowRight", steps)
        assert self.caret() == end, f"the selection ends at {self.caret()}, not at {end}"

    def write(self, *paragraphs: str) -> None:
        """Types ``paragraphs`` into an empty text, with Enter between them, and waits until the device has them all."""
        for k, paragraph in enumerate(paragraphs):
            if k:
                self.press("Enter")
            self.type(paragraph)
        self.settle()

    def _place_of(self, words: str) -> tuple[int, int]:
        paragraphs = self.paragraphs()
        places = [(k, p.index(words)) for k, p in enumerate(paragraphs) if words in p]
        assert len(places) == 1 and paragraphs[places[0][0]].count(words) == 1, f"{words!r} not once in {paragraphs}"
        return places[0]

    def _move_caret_to(self, place: tuple[int, int]) -> None:
        steps = sum(len(p) + 1 for p in self.paragraphs())
        for _ in range(steps):
            caret = self.caret()
            assert caret is not None, "the window draws no caret"
            if caret == place:
                return
            self.press("ArrowRight" if caret < place else "ArrowLeft")
        raise AssertionError(f"the caret did not reach {place}: it is at {self.caret()}")

    def _box(self) -> Locator:
        return self.window.page.get_by_test_id("device-text")
