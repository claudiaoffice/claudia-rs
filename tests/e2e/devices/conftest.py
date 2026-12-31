"""The fixtures of the device harness (Taiga #1049): ``devices`` starts real ``claudia`` programs, all stopped when
the test ends; ``browser`` is one Chromium for the run. A test that fails shows what every device and window said."""

from __future__ import annotations

from collections.abc import Callable, Generator, Iterator
from pathlib import Path

import pytest
from playwright.sync_api import Browser, sync_playwright

from claudia_devices import HarnessDevice, HarnessDevices
from claudia_windows import HarnessWindow, answer, hello, launch_chromium


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(
    item: pytest.Item, call: pytest.CallInfo[None]
) -> Generator[None, pytest.TestReport, pytest.TestReport]:
    """Keeps each phase's report on the test, so that its fixtures know at their end whether it failed."""
    report = yield
    setattr(item, f"report_{call.when}", report)
    return report


def _failed(request: pytest.FixtureRequest) -> bool:
    """Whether the test failed, in its setup or in itself."""
    reports = (getattr(request.node, f"report_{when}", None) for when in ("setup", "call"))
    return any(report is not None and report.failed for report in reports)


@pytest.fixture
def devices(tmp_path: Path, request: pytest.FixtureRequest) -> Iterator[HarnessDevices]:
    """The test's devices, each with a data folder of its own under the test's folder."""
    started = HarnessDevices(tmp_path)
    try:
        yield started
    finally:
        started.stop_all()
        if _failed(request):
            request.node.add_report_section("teardown", "claudia devices", started.logs_of_all())


@pytest.fixture(scope="session")
def browser() -> Iterator[Browser]:
    """One Chromium for every test of the run."""
    with sync_playwright() as play:
        chromium = launch_chromium(play)
        try:
            yield chromium
        finally:
            chromium.close()


@pytest.fixture
def windows(browser: Browser, request: pytest.FixtureRequest) -> Iterator[Callable[[HarnessDevice], HarnessWindow]]:
    """Opens a window on a device; every window opened is closed when the test ends, and the test fails when one
    logged an error to its console that is not expected today (``claudia_windows.EXPECTED_TODAY``)."""
    opened: list[HarnessWindow] = []

    def open_on(device: HarnessDevice) -> HarnessWindow:
        window = HarnessWindow.open(browser, device)
        opened.append(window)
        return window

    try:
        yield open_on
    finally:
        if _failed(request):
            request.node.add_report_section("teardown", "browser windows", "\n".join(w.said() for w in opened))
        unexpected = [window.said() for window in opened if window.unexpected_console_errors()]
        for window in opened:
            window.page.close()
    assert not unexpected, "a window logged errors to its console:\n" + "\n".join(unexpected)


@pytest.fixture
def sign_in(windows: Callable[[HarnessDevice], HarnessWindow]) -> Callable[[HarnessDevice, str], None]:
    """Signs Ana in to a document on a device. A document is sealed (D3193): until somebody signs in, after every start
    of the program, the device only keeps it, and gives no fingerprint of it (D3267)."""

    def sign_in_to(device: HarnessDevice, document: str) -> None:
        window = windows(device)
        window.load_no_web_build()
        frames, _ = window.talk(document, [hello()])
        assert "result" in answer(frames, 1), frames

    return sign_in_to
