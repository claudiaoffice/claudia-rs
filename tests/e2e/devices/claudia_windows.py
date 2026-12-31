"""Browser windows on ``claudia`` devices (Taiga #1049): a Chromium page that loads the web build a device serves, and
keeps what the page said and asked, for a test to read and for a failure to show.

Typing into a document through the web client waits for its session on protocol 4 (Taiga #1048) and its text view
(#1055): those tasks add the ways to open a document and type here, beside ``load``. Until then ``talk`` speaks
protocol 4 to a device's window socket from the page itself (Taiga #1042).
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field
from typing import Any

from playwright.sync_api import Browser, Page, Playwright, Request, Response

from claudia_devices import HarnessDevice

#: A Chromium that is already there, for a machine that will not download Playwright's (as ``tests/e2e`` reads it).
CHROMIUM = "CLAUDIA_CHROMIUM"
#: How long a page may take to load, in milliseconds.
LOAD_MILLISECONDS = 30_000
#: How long a device may take to answer a window's request, in milliseconds.
ANSWER_MILLISECONDS = 10_000

#: Opens a window's WebSocket in the page, sends each frame and waits for the answer with its id, then closes unless
#: told to keep it open: every frame that came, in order, then the close code (``null`` when kept open). It runs in the
#: browser, so the socket is a real browser's.
TALK = """
async ([url, requests, waitMs, keepOpen]) => {
  const socket = new WebSocket(url)
  const came = []
  let wake = () => {}
  socket.onmessage = (message) => { came.push(JSON.parse(message.data)); wake() }
  const closed = new Promise((done) => { socket.onclose = (event) => { done(event.code); wake() } })
  await new Promise((open, fail) => { socket.onopen = open; socket.onerror = () => fail(new Error('no socket')) })
  for (const request of requests) {
    socket.send(JSON.stringify(request))
    const deadline = Date.now() + waitMs
    while (!came.some((frame) => frame.id === request.id && 'ok' in frame)) {
      if (Date.now() > deadline || socket.readyState === WebSocket.CLOSED) throw new Error(`no answer to ${request.id}`)
      await new Promise((woken) => { wake = woken; setTimeout(woken, 50) })
    }
  }
  if (keepOpen) return { frames: came, code: null }
  socket.close(1000)
  return { frames: came, code: await closed }
}
"""
#: The password of every user of the tests, as in ``harness/signing-in.ts``.
PASSWORD = "Thesis-2027"

#: The console errors the web client logs today only because the program does not serve yet what the page asks for,
#: each matched as part of the message; a window's other errors fail its test (coding standards §2). Each goes when
#: the task that serves it lands. `/api/admin/status` is answered with the page for now and logs nothing.
EXPECTED_TODAY = (
    # The front page's presence socket (web/app/lib/presence.ts): the program answers /api/presence with the page,
    # as it serves no WebSocket yet. Goes with Taiga #1042 (the windows' sockets) and #1048 (the session layer).
    "/api/presence' failed",
)


def hello(**more: Any) -> dict[str, Any]:
    """Protocol 4's hello, request 1: how every test in Python signs in (E18.14)."""
    return {"id": 1, "method": "hello", "params": {"protocol": 4, "user": "Ana", "password": PASSWORD, **more}}


def answer(frames: list[dict[str, Any]], request: int) -> dict[str, Any]:
    """The answer to ``request`` among ``frames``."""
    (found,) = [frame for frame in frames if frame.get("id") == request and "ok" in frame]
    return found


def launch_chromium(play: Playwright) -> Browser:
    """Chromium, from ``$CLAUDIA_CHROMIUM`` if it is set, else Playwright's own."""
    where = os.environ.get(CHROMIUM)
    return play.chromium.launch(executable_path=where) if where else play.chromium.launch()


@dataclass
class HarnessWindow:
    """One browser page on one device: what its console said, and every answer the device gave it."""

    device: HarnessDevice
    page: Page
    console: list[str] = field(default_factory=list)
    answers: list[tuple[int, str]] = field(default_factory=list)
    failed: list[str] = field(default_factory=list)

    @classmethod
    def open(cls, browser: Browser, device: HarnessDevice) -> HarnessWindow:
        """A new page of its own on ``device``, not loaded yet."""
        window = cls(device, browser.new_page())
        window.page.on("console", lambda message: window.console.append(f"{message.type}: {message.text}"))
        window.page.on("response", window._answered)
        window.page.on("requestfailed", window._failed)
        return window

    def load(self, path: str = "/") -> int:
        """Loads ``path`` of the device's web build and returns the status the device answered it with."""
        answer = self.page.goto(f"{self.device.url}{path}", timeout=LOAD_MILLISECONDS, wait_until="load")
        assert answer is not None, f"{self.device.name} gave no answer for {path}"
        return answer.status

    def load_no_web_build(self) -> None:
        """Loads a page of the device that needs no web build, its list of documents, so that ``talk`` can be used."""
        assert self.load("/api/docs") == 200

    def talk(
        self, document: str, requests: list[dict[str, Any]], keep_open: bool = False
    ) -> tuple[list[dict[str, Any]], int | None]:
        """Opens the window socket of ``document`` on the device from the page, sends ``requests`` one at a time, each
        once the one before is answered, then closes it, unless ``keep_open``, as a window still open when its device
        is killed: every frame the device sent, and the close code (``None`` when kept open). The page must be on the
        device's origin, as the web client is: Chromium keeps other pages from reaching 127.0.0.1."""
        assert self.page.url.startswith(self.device.url), f"load a page of {self.device.name} first"
        url = self.device.url.replace("http://", "ws://", 1) + f"/api/docs/{document}/ws"
        talked = self.page.evaluate(TALK, [url, requests, ANSWER_MILLISECONDS, keep_open])
        return talked["frames"], talked["code"]

    def unexpected_console_errors(self) -> list[str]:
        """The errors the page logged to its console, but for those expected today (``EXPECTED_TODAY``)."""
        errors = (line for line in self.console if line.startswith("error: "))
        return [line for line in errors if not any(expected in line for expected in EXPECTED_TODAY)]

    def assets_not_served(self) -> list[tuple[int, str]]:
        """The files of the web build (``/_nuxt/``) the page asked for and the device did not serve."""
        return [(status, url) for status, url in self.answers if "/_nuxt/" in url and status != 200]

    def said(self) -> str:
        """What the page said and was refused, for a test that failed."""
        lines = [f"window on {self.device.name}:", *self.console, *self.failed]
        lines += [f"{status} {url}" for status, url in self.answers if status >= 400]
        return "\n".join(lines)

    def _answered(self, response: Response) -> None:
        self.answers.append((response.status, response.url))

    def _failed(self, request: Request) -> None:
        self.failed.append(f"failed: {request.url} ({request.failure})")
