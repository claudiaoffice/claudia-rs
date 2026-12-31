"""The device harness itself (Taiga #1049): real ``claudia`` programs started two and three at a time, stopped, killed
and started again, compared by their fingerprints, and opened in a browser."""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path

import pytest

from claudia_devices import ROOT, DeviceFingerprint, HarnessDevice, HarnessDevices, http_get, same_main, web_build
from claudia_windows import HarnessWindow

#: The seed documents (``tests/fixtures/documents``), made by ``claudia-server``'s ``seed_documents`` test.
SEEDS = ROOT / "tests" / "fixtures" / "documents"
#: The seed ``greeting``'s document id (D3110): its creating step's dot, another each time the seeds are written.
GREETING_ID = (SEEDS / "ID").read_text(encoding="utf-8").strip()
GREETING = {GREETING_ID: SEEDS / "greeting"}


def visible_text(fingerprint: DeviceFingerprint) -> str:
    """The document's one text, as main shows it."""
    texts = fingerprint.main["texts"]
    assert len(texts) == 1, texts
    return str(texts[0]["text"])


@pytest.mark.parametrize("count", [2, 3])
def test_devices_start_each_with_a_data_folder_and_port_of_its_own(devices: HarnessDevices, count: int) -> None:
    started = devices.start(count)
    assert len({device.port for device in started}) == count
    assert len({device.data for device in started}) == count
    for device in started:
        assert (device.data / "settings.toml").is_file()
        assert http_get(f"{device.url}/debug/documents/{GREETING_ID}/fingerprint")[0] == 404


@pytest.mark.parametrize("count", [2, 3])
def test_a_seeded_document_shows_one_main_on_every_device(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None], count: int
) -> None:
    started = devices.start(count, seeds=GREETING)
    for device in started:
        sign_in(device, GREETING_ID)
    shown = [device.fingerprint(GREETING_ID) for device in started]
    same_main(shown)
    assert visible_text(shown[0]) == "Hello world"
    assert shown[0].main["registers"] == [{"key": {"property": "title", "thing": None}, "value": {"Text": "Greeting"}}]
    assert [each.author_place for each in shown] == [None] * count


def test_a_device_stopped_and_started_again_shows_what_it_showed(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None]
) -> None:
    ana, ben = devices.start(2, seeds=GREETING)
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    before = ben.fingerprint(GREETING_ID)
    port = ben.port
    assert ben.stop() == 0
    assert not ben.running
    ben.start()
    assert ben.port == port
    sign_in(ben, GREETING_ID)
    same_main([before, ben.fingerprint(GREETING_ID), ana.fingerprint(GREETING_ID)])


def test_a_device_killed_and_started_again_shows_what_it_showed(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None]
) -> None:
    ana, ben = devices.start(2, seeds=GREETING)
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    before = ben.fingerprint(GREETING_ID)
    ben.kill()
    assert not ben.running
    ben.start()
    sign_in(ben, GREETING_ID)
    same_main([before, ben.fingerprint(GREETING_ID), ana.fingerprint(GREETING_ID)])
    assert "--- ben-2.log" in ben.log_text()


def test_a_device_that_cannot_start_says_why(devices: HarnessDevices, tmp_path: Path) -> None:
    (ana,) = devices.start(1)
    twin = HarnessDevice(name="twin", author="Ana", data=ana.data, logs=tmp_path / "logs")
    devices.all.append(twin)  # stopped with the others, should it start after all
    with pytest.raises(AssertionError, match="another claudia program uses this data folder"):
        twin.start()


def test_mains_that_differ_are_shown_side_by_side() -> None:
    ana = DeviceFingerprint(GREETING_ID, {"heads": [1]}, None)
    ben = DeviceFingerprint(GREETING_ID, {"heads": [2]}, None)
    same_main([ana, DeviceFingerprint(GREETING_ID, {"heads": [1]}, None)])
    with pytest.raises(AssertionError, match=r'(?s)\{"heads": \[1\]\}.*\{"heads": \[2\]\}'):
        same_main([ana, ben])


@pytest.mark.parametrize("count", [2, 3])
def test_the_web_build_loads_from_every_device_in_a_browser(
    devices: HarnessDevices,
    windows: Callable[[HarnessDevice], HarnessWindow],
    sign_in: Callable[[HarnessDevice, str], None],
    count: int,
) -> None:
    started = devices.start(count, web=web_build(), seeds=GREETING)
    for device in started:
        window = windows(device)
        assert window.load() == 200
        window.page.locator("h1").first.wait_for(state="visible")
        assert window.assets_not_served() == []
        sign_in(device, GREETING_ID)
    same_main(device.fingerprint(GREETING_ID) for device in started)


def test_a_device_started_again_serves_its_web_build_again(
    devices: HarnessDevices, windows: Callable[[HarnessDevice], HarnessWindow]
) -> None:
    (ana,) = devices.start(1, web=web_build())
    assert ana.stop() == 0
    ana.start()
    assert windows(ana).load() == 200


def test_a_windows_console_errors_are_told_apart_from_the_ones_expected_today(
    devices: HarnessDevices, windows: Callable[[HarnessDevice], HarnessWindow]
) -> None:
    (ana,) = devices.start(1, web=web_build())
    window = windows(ana)
    window.load()
    window.page.evaluate("console.error('boom')")
    window.page.evaluate("console.error(\"WebSocket connection to 'ws://x/api/presence' failed\")")
    window.page.evaluate("console.warn('only a warning')")
    assert window.unexpected_console_errors() == ["error: boom"]
    window.console.clear()
