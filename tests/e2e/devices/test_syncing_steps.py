"""Syncing steps between real ``claudia`` programs (Taiga #1059): a device that lacks a document's steps gets them from
the devices it connects to, also from one it reaches only through another, and after it was stopped or killed.
Nothing is typed yet (Taiga #1042, #1044): the steps are a seed document's, written before the devices start."""

from __future__ import annotations

from collections.abc import Callable

import pytest

from claudia_devices import ROOT, HarnessDevice, HarnessDevices, agree

#: The seed documents (``tests/fixtures/documents``), made by ``claudia-server``'s ``seed_documents`` test.
SEEDS = ROOT / "tests" / "fixtures" / "documents"
#: The seed ``greeting`` under its document id, the dot of its creating step (D3161), as connections need: with all its
#: steps, and as a device has it that has only the first of them.
GREETING_ID = (SEEDS / "ID").read_text(encoding="utf-8").strip()
GREETING = {GREETING_ID: SEEDS / "greeting"}
ITS_BEGINNING = {GREETING_ID: SEEDS / "beginning"}


def text_of(devices: HarnessDevices) -> str:
    """The document's one text, as main shows it on the devices, once they agree."""
    texts = agree(devices.all, GREETING_ID)[0].main["texts"]
    assert len(texts) == 1, texts
    return str(texts[0]["text"])


@pytest.mark.parametrize("count", [2, 3])
def test_devices_that_lack_a_documents_steps_get_them_from_the_one_that_has_them(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None], count: int
) -> None:
    devices.start(1, seeds=GREETING)
    devices.start(count - 1, seeds=ITS_BEGINNING)
    for device in devices.all:
        sign_in(device, GREETING_ID)
    assert text_of(devices) == "Hello world"


def test_a_device_that_lacks_the_steps_gets_them_from_one_that_got_them_itself(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None]
) -> None:
    (ana,) = devices.start(1, seeds=GREETING)
    (ben,) = devices.start(1, seeds=ITS_BEGINNING)
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    assert text_of(devices) == "Hello world"
    assert ana.stop() == 0
    (cleo,) = devices.start(1, seeds=ITS_BEGINNING)
    sign_in(cleo, GREETING_ID)
    agree([ben, cleo], GREETING_ID)


def test_a_device_stopped_and_started_again_is_connected_again(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None]
) -> None:
    ana, ben = devices.start(2, seeds=ITS_BEGINNING)
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    agree([ana, ben], GREETING_ID)
    assert ana.stop() == 0
    ana.seed(GREETING_ID, SEEDS / "greeting")
    ana.start()
    sign_in(ana, GREETING_ID)
    assert text_of(devices) == "Hello world"


def test_a_device_killed_and_started_again_dials_again(
    devices: HarnessDevices, sign_in: Callable[[HarnessDevice, str], None]
) -> None:
    (ana,) = devices.start(1, seeds=ITS_BEGINNING)
    (ben,) = devices.start(1, seeds=ITS_BEGINNING)
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    agree([ana, ben], GREETING_ID)
    ben.kill()
    ana.stop()
    ana.seed(GREETING_ID, SEEDS / "greeting")
    ana.start()
    ben.start()
    for device in (ana, ben):
        sign_in(device, GREETING_ID)
    assert text_of(devices) == "Hello world"
