"""Browser windows on ``claudia`` devices (Taiga #1049): a Chromium page that loads the web build a device serves, and
keeps what the page said and asked, for a test to read and for a failure to show.

Typing into a document waits for the web client's session on protocol 4 (Taiga #1048) and its text view (#1055):
those tasks add the ways to open a document and type here, beside ``load``.
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field

from playwright.sync_api import Browser, Page, Playwright, Request, Response

from claudia_devices import HarnessDevice

#: A Chromium that is already there, for a machine that will not download Playwright's (as ``tests/e2e`` reads it).
CHROMIUM = "CLAUDIA_CHROMIUM"
#: How long a page may take to load, in milliseconds.
LOAD_MILLISECONDS = 30_000
#: The console errors the web client logs today only because the program does not serve yet what the page asks for,
#: each matched as part of the message; a window's other errors fail its test (coding standards §2). Each goes when
#: the task that serves it lands. `/api/docs` and `/api/admin/status` are answered with the page for now and log
#: nothing.
EXPECTED_TODAY = (
    # The front page's presence socket (web/app/lib/presence.ts): the program answers /api/presence with the page,
    # as it serves no WebSocket yet. Goes with Taiga #1042 (the windows' sockets) and #1048 (the session layer).
    "/api/presence' failed",
)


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
