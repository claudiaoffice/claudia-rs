"""What a visitor is greeted with, end to end: each app on the one server of all three, and a server of one app (UX-10).

This is the one test that drives a real browser. Everything else about the web app is checked by vitest against
``web/app/lib``, which is why UX-10 went unnoticed: the server said which app it served, the page threw that away
and worked the app out from the first document it listed instead, and on a fresh machine there are no documents.
Three servers then greeted everybody as computes. Nothing below that line could see it — the launcher was right,
the servers were right, ``/api/docs`` was right, and only the rendered page was wrong.

So the test starts servers as a person can, opens them in Chromium, and reads what is on the screen. Since D430
one server hosts every app and ``./start.sh`` starts that one; the app is named in the address (``?app=``, D433,
which is how ``./start.sh <app>`` opens it). A server of one app is still started the old way (``--model``, D433) and
greets with its own app with no ``?app=`` at all; that stays covered. It is deliberately not in the main suite: it needs
the web app built and a browser installed, and it starts two servers. ``scripts/check_debt.py`` runs it as its own step
and skips it, saying why, when either is missing.

What it asserts, and what it does not: ``data-app`` on the document element, which is the page's own statement of
which app it thinks it is, and that every front page has a headline. It does **not** hardcode the
wording — that is copy, it will be translated, and a test that pins it would have to be edited every time somebody
improves a sentence.
"""

from __future__ import annotations

import os
import socket
import subprocess
import sys
import time
from collections.abc import Iterator
from contextlib import closing
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent.parent
ENDS_WITH_PARENT = Path(__file__).resolve().parent / "ends_with_parent.py"  # see that file (PROC-93)
BUILT = ROOT / "web" / ".output" / "public"
LAUNCHER = ROOT / "scripts" / "start.py"  # what test_computes_grid.py starts: ./start.sh, the server of every app
#: The apps of the suite, and the document model of the one that also runs alone (a server of one app, D433).
APPS = ("computes", "composes", "creates")
ALONE = ("creates", "claudia_creates:SlideModel")
START_SECONDS = 90.0


def chromium_at() -> str | None:
    """``$CLAUDIA_CHROMIUM``, for a machine that already has a browser and will not download another.

    The same idea as ``$CLAUDIA_CLIENT_PYTHON`` for the Linux client's tests: a packager, an air-gapped build or a
    sandbox that cannot reach Playwright's download host points this at a Chromium it already has.
    """
    return os.environ.get("CLAUDIA_CHROMIUM") or None


def _launch(play):
    """Start Chromium, from ``$CLAUDIA_CHROMIUM`` if it is set and from Playwright's own copy otherwise."""
    where = chromium_at()
    return play.chromium.launch(executable_path=where) if where else play.chromium.launch()


#: Why nothing that serves the web app can run here (``""``: it can). The specs ask only this: they start the browser
#: the run asked for themselves and skip with its name when it is missing (PROC-59: asking for Chromium here skipped
#: every scenario of the Firefox job, which has no Chromium).
NOT_BUILT = (
    "" if (BUILT / "index.html").is_file() else "the web app is not built (run `npm install && npm run build` in web/)"
)


def _why_not() -> str:
    """Why this test cannot run here, or ``""`` if it can. The same words ``check_debt.py`` prints."""
    if NOT_BUILT:
        return NOT_BUILT
    try:
        from playwright.sync_api import sync_playwright
    except ImportError:
        return "playwright is not installed (`uv sync`)"
    try:
        with sync_playwright() as play:
            _launch(play).close()
    except Exception:  # noqa: BLE001 - any failure to start the browser is the same answer: it is not usable here
        return "no chromium for playwright (`uv run playwright install chromium`, or set $CLAUDIA_CHROMIUM)"
    return ""


SKIP = _why_not()
pytestmark = pytest.mark.skipif(bool(SKIP), reason=SKIP)


def _free_port_block(count: int) -> int:
    """The first of ``count`` consecutive free ports."""
    for _ in range(50):
        with closing(socket.socket()) as probe:
            probe.bind(("127.0.0.1", 0))
            first = probe.getsockname()[1]
        if first + count > 65535:
            continue
        if all(_is_free(first + offset) for offset in range(count)):
            return first
    raise RuntimeError(f"no block of {count} free ports")


def _is_free(port: int) -> bool:
    with closing(socket.socket()) as probe:
        try:
            probe.bind(("127.0.0.1", port))
        except OSError:
            return False
    return True


def _wait_for(ports: list[int], processes: list[subprocess.Popen]) -> None:
    """Wait until every port answers, or say what a server printed instead."""
    deadline = time.monotonic() + START_SECONDS
    while time.monotonic() < deadline:
        for process in processes:
            if process.poll() is not None:
                raise AssertionError(f"a server stopped early:\n{process.communicate()[0]}")
        if all(not _is_free(port) for port in ports):
            return
        time.sleep(0.25)
    for process in processes:
        process.kill()
    raise AssertionError(f"the servers did not come up in {START_SECONDS:.0f}s")


@pytest.fixture(scope="module")
def servers(tmp_path_factory: pytest.TempPathFactory) -> Iterator[dict[str, int]]:
    """A server of all three apps and a server of one app, each with its own documents folder: name to port."""
    first = _free_port_block(2)
    ports = {"suite": first, "alone": first + 1}
    options = {"suite": [], "alone": ["--model", ALONE[1]]}
    processes = []
    for name, port in ports.items():
        folder = tmp_path_factory.mktemp(name)
        command = [
            sys.executable,
            "-m",
            "claudia_server",
            "--no-tls",
            *options[name],
            "--port",
            str(port),
            "--web",
            str(BUILT),
            "--dir",
            str(folder / "documents"),
            "--state-dir",
            str(folder / "state"),
        ]
        command = [sys.executable, str(ENDS_WITH_PARENT), str(os.getpid()), *command]  # gone with this run (PROC-93)
        processes.append(
            subprocess.Popen(
                command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True
            )
        )
    try:
        _wait_for(list(ports.values()), processes)
        yield ports
    finally:
        for process in processes:
            process.kill()
            process.wait(timeout=30)


@pytest.fixture(scope="module")
def greetings(servers: dict[str, int]) -> dict[str, dict[str, str]]:
    """What each address's landing page says about itself, with no document anywhere: the state UX-10 was about.
    Keyed by the app the address stands for: the three apps of the suite, and ``"alone"``, a server of one app."""
    from playwright.sync_api import sync_playwright

    addresses = {app: f"http://127.0.0.1:{servers['suite']}/?app={app}" for app in APPS}
    addresses["alone"] = f"http://127.0.0.1:{servers['alone']}/"
    seen: dict[str, dict[str, str]] = {}
    with sync_playwright() as play:
        browser = _launch(play)
        try:
            for name, address in addresses.items():
                page = browser.new_page()
                page.goto(address, wait_until="networkidle")
                page.wait_for_selector("h1")
                seen[name] = {
                    "app": page.evaluate("document.documentElement.dataset.app || ''"),
                    "headline": page.locator("h1").first.inner_text().strip(),
                }
                page.close()
        finally:
            browser.close()
    return seen


def test_every_address_says_which_app_it_serves(greetings: dict[str, dict[str, str]]) -> None:
    said = {name: seen["app"] for name, seen in greetings.items()}
    assert said == {**{app: app for app in APPS}, "alone": ALONE[0]}, (
        "an address greeted a visitor as another app. Before UX-10 the page worked this out from the first document "
        f"it listed, so an empty server fell back to computes whatever it served. Saw: {said}"
    )


def test_every_front_page_greets_somebody(greetings: dict[str, dict[str, str]]) -> None:
    """A landing page with no headline is the empty page UX-10 was about. (On the server of all three apps the front
    page is headed by the place whichever ``?app=`` the address has, D444, so the headlines of the apps are not told
    apart there; a server of one app greets with the words of its app.)"""
    headlines = {name: seen["headline"] for name, seen in greetings.items()}
    assert all(headlines.values()), f"a landing page greeted nobody at all: {headlines}"
