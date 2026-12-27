"""Real ``claudia`` devices for the end-to-end tests of the P2P cut (Taiga #1049): the programs of the Rust core, each
with a data folder of its own, on ports it reads from its own log, stopped, killed and started again by the test, and
read over the debug route for their fingerprints.

``tests/e2e/live.py`` does the same for the Python server; this module is its counterpart for the Rust program, and
imports nothing of the Python server. A test starts devices with ``HarnessDevices.start`` (the ``devices``
fixture), reads ``HarnessDevice.fingerprint`` of each and compares them with ``same_main``.

What the harness cannot do yet, and which task adds it, is listed in ``README.md``.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Iterable
from dataclasses import dataclass, field
from pathlib import Path
from typing import IO, Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
#: Ends a program when the test process ends, however it ends (PROC-93); Linux only. On macOS and Windows a program
#: of a test process that is itself killed runs on, and the ``devices`` fixture's end is all that stops it.
ENDS_WITH_PARENT = HERE.parent / "ends_with_parent.py"
#: The program to start: ``$CLAUDIA_BINARY``, else the debug build of the workspace.
BINARY = "CLAUDIA_BINARY"
#: The web build to serve: ``$CLAUDIA_WEB``, else ``web/.output/public``.
WEB = "CLAUDIA_WEB"
#: How long a program may take to say where it listens, and to end once stopped.
START_SECONDS = 30.0
STOP_SECONDS = 30.0
#: The line the program logs once it serves (``program::run_until``): where its web build and windows are served.
LISTENING = re.compile(r"\blistening address=127\.0\.0\.1:(\d+)")
#: The line the program logs next: where other devices connect to it (D3160, Taiga #1059).
LISTENING_FOR_DEVICES = re.compile(r"\blistening for devices address=127\.0\.0\.1:(\d+)")
#: How long devices may take to agree on a document, polled over the debug route.
AGREE_SECONDS = 30.0
#: The colours a log may carry, taken out before a line is read: the program colours only a terminal, but a test that
#: runs it under one must not lose the line.
COLOURS = re.compile(r"\x1b\[[0-9;]*m")
#: The authors of the devices, in the order they are started; a fourth device is ``device-3``.
AUTHORS = ("Ana", "Ben", "Cleo")
#: How a device is stopped as a person stops it (``HarnessDevice.stop``): Ctrl-C on Linux and macOS; on Windows, where
#: one program can send another only Ctrl-Break, and only to a process group of its own, each program is started in
#: one, and ``claudia`` stops at Ctrl-Break as it does at Ctrl-C (``program::interrupted``).
if sys.platform == "win32":
    STOP_SIGNAL = signal.CTRL_BREAK_EVENT
    GROUP_OF_ITS_OWN = subprocess.CREATE_NEW_PROCESS_GROUP
else:
    STOP_SIGNAL = signal.SIGINT
    GROUP_OF_ITS_OWN = 0


def claudia_binary() -> Path:
    """The ``claudia`` program the devices run; an ``AssertionError`` that says how to build it when it is missing."""
    named = os.environ.get(BINARY)
    exe = "claudia.exe" if sys.platform == "win32" else "claudia"
    binary = Path(named) if named else ROOT / "target" / "debug" / exe
    assert binary.is_file(), f"no claudia program at {binary}: run `cargo build --bin claudia`, or set ${BINARY}"
    return binary


def web_build() -> Path:
    """The web build the devices serve; an ``AssertionError`` that says how to build it when it is missing."""
    named = os.environ.get(WEB)
    built = Path(named) if named else ROOT / "web" / ".output" / "public"
    assert (built / "index.html").is_file(), f"no web build at {built}: run `npm ci && npm run build` in web/"
    return built


@dataclass(frozen=True)
class DeviceFingerprint:
    """What one device shows of one document, read over its debug route (D3100): main's fingerprint (its heads, what
    it holds back and its content), and the place of the device's author. Devices that have met agree on ``main``;
    after "both wrote" their authors' places differ, and each device is compared on its own (the design skeleton,
    §3.3)."""

    document: str
    #: Main's fingerprint, as the device answered it (``MainFingerprint`` of ``claudia-server``).
    main: dict[str, Any]
    #: Where the device's author works; ``None`` until Taiga #1063 keeps it (``AuthorPlace``, ``place.toml``).
    author_place: Any

    @property
    def main_digest(self) -> str:
        """A digest of main's part: equal on two devices exactly when their mains are."""
        canonical = json.dumps(self.main, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
        return hashlib.sha256(canonical.encode()).hexdigest()


def same_main(fingerprints: Iterable[DeviceFingerprint]) -> None:
    """Asserts that every fingerprint shows the same main of the same document; on failure, says what each shows."""
    shown = list(fingerprints)
    assert shown, "no fingerprints to compare"
    documents = {each.document for each in shown}
    assert len(documents) == 1, f"fingerprints of different documents: {sorted(documents)}"
    digests = {each.main_digest for each in shown}
    assert len(digests) == 1, "the devices show different mains:\n" + "\n".join(
        json.dumps(each.main, sort_keys=True, ensure_ascii=False) for each in shown
    )


@dataclass
class HarnessDevice:
    """One ``claudia`` program of a test: its data folder and ports, kept across a stop and a start again, so that a
    browser and the other devices find it where it was."""

    name: str
    author: str
    data: Path
    logs: Path
    #: The devices it is to connect to at its next start, as :meth:`connect_to` keeps them.
    _to_meet: list[HarnessDevice] = field(default_factory=list)
    #: The web build it serves (``--web``), at every start; ``None``: none.
    web: Path | None = None
    #: Where it serves the web build, its windows and the debug route; set by its first start.
    port: int | None = None
    #: Where its listener takes connections from other devices (``--listen``), as ``127.0.0.1:<port>``; set by its
    #: first start, and the same after that, so that the devices that dial it find it again.
    peer_address: str | None = None
    _process: subprocess.Popen[bytes] | None = None
    _starts: int = 0

    @property
    def url(self) -> str:
        """The address of its web build, once started."""
        assert self.port is not None, f"{self.name} was never started"
        return f"http://127.0.0.1:{self.port}"

    @property
    def running(self) -> bool:
        """Whether its program runs."""
        return self._process is not None and self._process.poll() is None

    def seed(self, document: str, fixture: Path) -> None:
        """Puts the document of the folder ``fixture`` into the working folder, before the program starts, as a person
        copies a claudia file: the program makes the rest (D3074, D3220). ``document`` is the document's id, its
        creating step's dot as ``<16 hex digits>-<counter>``; the program reads it from the file (D3110), and the file
        is called so here only to be found and replaced by a later seed."""
        assert not self.running, f"{self.name} runs: seed before it starts"
        self.working_folder.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(fixture / "document.jsonl", self.working_folder / f"{document}.claudia")

    @property
    def working_folder(self) -> Path:
        """Where the program keeps its documents: in the data folder, as one is named with ``--data`` (D3222)."""
        return self.data / "Claudia"

    def connect_to(self, other: HarnessDevice) -> None:
        """Connects it, once it is started, to ``other``, which runs then, as two people do it: this one sends each
        document it has to ``other``, whose person accepts. They stay places of each other after a restart. The one way
        tests connect two devices (E18.14)."""
        assert other.peer_address is not None, f"{other.name} was never started"
        self._to_meet.append(other)

    def _meet(self, other: HarnessDevice) -> None:
        """Sends each document this device has to ``other`` over its HTTP routes (D3214), and accepts it there."""
        status, listed = http_get(f"{self.url}/api/docs")
        assert status == 200, f"{self.name} did not list its documents: {status} {listed!r}"
        for document in json.loads(listed)["documents"]:
            to = {"address": other.peer_address}
            status, made = http_post(f"{self.url}/api/device/offers", {"document": document["id"], "to": to})
            assert status == 200, f"{self.name} could not send a document: {status} {made!r}"
            offer = json.loads(made)["offer"]
            deadline = time.monotonic() + AGREE_SECONDS
            while (accepted := http_post(f"{other.url}/api/device/offers/{offer}/accept")[0]) != 204:
                assert accepted == 409 and time.monotonic() < deadline, f"{other.name} was not asked: {accepted}"
                time.sleep(0.02)

    def start(self) -> None:
        """Starts its program and returns once it says where it listens: on any free port the first time, on the same
        port and with the same web build after that. Its standard error goes to a log of its own, one per start."""
        assert not self.running, f"{self.name} runs already"
        command = [str(claudia_binary()), "--data", str(self.data), "--port", str(self.port or 0), "--debug"]
        command += ["--listen", self.peer_address or "127.0.0.1:0"]
        command += ["--author-name", self.author]
        if self.web is not None:
            command += ["--web", str(self.web)]
        if sys.platform == "linux":
            command = [sys.executable, str(ENDS_WITH_PARENT), str(os.getpid()), *command]
        self._starts += 1
        log = self.logs / f"{self.name}-{self._starts}.log"
        quiet = subprocess.DEVNULL
        self._process = subprocess.Popen(
            command, stdin=quiet, stdout=quiet, stderr=subprocess.PIPE, creationflags=GROUP_OF_ITS_OWN
        )
        port, peer_port = _wait_for_listening(self._process, log)
        assert self.port in (None, port), f"{self.name} came back on port {port}, not {self.port}"
        self.port = port
        peer_address = f"127.0.0.1:{peer_port}"
        assert self.peer_address in (None, peer_address), f"{self.name} came back for devices at {peer_address}"
        self.peer_address = peer_address
        while self._to_meet:
            other = self._to_meet.pop(0)
            if other.running:
                self._meet(other)

    def stop(self) -> int:
        """Stops its program as Ctrl-C does, so that it closes every document cleanly, and says how it ended: with
        SIGINT, or on Windows, which has none, with Ctrl-Break to the process group it was started in."""
        process = self._running_process()
        process.send_signal(STOP_SIGNAL)
        return process.wait(timeout=STOP_SECONDS)

    def kill(self) -> None:
        """Kills its program at once, as a crash or a pulled plug does: nothing is closed cleanly."""
        process = self._running_process()
        process.kill()
        process.wait(timeout=STOP_SECONDS)

    def fingerprint(self, document: str) -> DeviceFingerprint:
        """What it shows of ``document`` now, read over its debug route."""
        status, body = http_get(f"{self.url}/debug/documents/{urllib.parse.quote(document, safe='')}/fingerprint")
        assert status == 200, f"{self.name} gave no fingerprint of {document}: {status} {body!r}"
        answer = json.loads(body)
        return DeviceFingerprint(answer["document"], answer["main"], answer["author_place"])

    def log_text(self) -> str:
        """Everything its program said, every start of it, in order."""
        logs = sorted(self.logs.glob(f"{self.name}-*.log"), key=lambda log: int(log.stem.rsplit("-", 1)[1]))
        return "\n".join(f"--- {log.name}\n{log.read_text(errors='replace')}" for log in logs)

    def _running_process(self) -> subprocess.Popen[bytes]:
        assert self._process is not None and self.running, f"{self.name} does not run"
        return self._process


def _wait_for_listening(process: subprocess.Popen[bytes], log: Path) -> tuple[int, int]:
    """The ports ``process`` says it listens at, for windows and for other devices, read from its standard error,
    which is copied to ``log`` as it comes by a thread that reads it to the end, so that a full pipe never blocks the
    program."""
    said = threading.Event()
    port: list[int] = []
    assert process.stderr is not None
    copier = threading.Thread(target=_copy_log, args=(process.stderr, log, said, port), daemon=True)
    copier.start()
    if not said.wait(timeout=START_SECONDS):
        process.kill()
        process.wait(timeout=STOP_SECONDS)
        said_so_far = log.read_text(errors="replace")
        raise AssertionError(f"claudia did not say where it listens in {START_SECONDS:.0f} s:\n{said_so_far}")
    if len(port) < 2:
        process.wait(timeout=STOP_SECONDS)
        copier.join(timeout=STOP_SECONDS)
        raise AssertionError(f"claudia ended before it listened:\n{log.read_text(errors='replace')}")
    return port[0], port[1]


def _copy_log(stream: IO[bytes], log: Path, said: threading.Event, port: list[int]) -> None:
    """Copies ``stream`` to ``log`` line by line; puts the port of the listening line in ``port``, then that of the
    line for devices, which comes after it, and sets ``said`` then, or when the stream ends without them. Closes
    ``stream`` at its end."""
    with stream, log.open("wb") as out:
        for line in stream:
            out.write(line)
            out.flush()
            text = COLOURS.sub("", line.decode(errors="replace"))
            looked_for = LISTENING if not port else LISTENING_FOR_DEVICES
            found = looked_for.search(text)
            if found and not said.is_set():
                port.append(int(found.group(1)))
                if len(port) == 2:
                    said.set()
    said.set()


def agree(devices: Iterable[HarnessDevice], document: str) -> list[DeviceFingerprint]:
    """The fingerprints of ``document`` on every one of ``devices``, once they show the same main: read again until
    they do, as a device serves its fingerprint before the steps its connections passed but it has not taken in;
    fails after ``AGREE_SECONDS`` with what each shows."""
    shown = list(devices)
    deadline = time.monotonic() + AGREE_SECONDS
    while True:
        fingerprints = [device.fingerprint(document) for device in shown]
        if len({each.main_digest for each in fingerprints}) == 1 or time.monotonic() > deadline:
            same_main(fingerprints)
            return fingerprints
        time.sleep(0.05)


def http_get(url: str) -> tuple[int, str]:
    """The status and body of a GET of ``url``; a refused request is an answer too."""
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            return answer.status, answer.read().decode()
    except urllib.error.HTTPError as refused:
        with refused:
            return refused.code, refused.read().decode(errors="replace")


def http_post(url: str, body: object = None) -> tuple[int, str]:
    """The status and body of a POST of ``body`` in JSON to ``url``; a refused request is an answer too."""
    data = b"" if body is None else json.dumps(body).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data=data), timeout=30) as answer:
            return answer.status, answer.read().decode()
    except urllib.error.HTTPError as refused:
        with refused:
            return refused.code, refused.read().decode(errors="replace")


class HarnessDevices:
    """The devices of one test, started in order, each connecting to those started before it; all stopped when the
    test ends."""

    def __init__(self, root: Path) -> None:
        self.root = root
        self.logs = root / "logs"
        self.logs.mkdir(parents=True, exist_ok=True)
        self.all: list[HarnessDevice] = []

    def make(self, count: int) -> list[HarnessDevice]:
        """``count`` more devices, not started: seed their data folders, then start them."""
        made = []
        for _ in range(count):
            number = len(self.all)
            author = AUTHORS[number] if number < len(AUTHORS) else f"device-{number}"
            device = HarnessDevice(name=author.lower(), author=author, data=self.root / author.lower(), logs=self.logs)
            self.all.append(device)
            made.append(device)
        return made

    def start(
        self, count: int, *, web: Path | None = None, seeds: dict[str, Path] | None = None
    ) -> list[HarnessDevice]:
        """``count`` more devices, each with the documents ``seeds`` names, started one after the other. Each sends its
        documents to every device started before it that still runs, so that each pair are places of each other."""
        made = self.make(count)
        for device in made:
            for document, fixture in (seeds or {}).items():
                device.seed(document, fixture)
            for other in self.all:
                if other.peer_address and other is not device:
                    device.connect_to(other)
            device.web = web
            device.start()
        return made

    def stop_all(self) -> None:
        """Stops every device still running; one that does not stop in time is killed."""
        for device in self.all:
            if device.running:
                try:
                    device.stop()
                except subprocess.TimeoutExpired:
                    device.kill()

    def logs_of_all(self) -> str:
        """What every device said, for a test that failed."""
        return "\n".join(f"=== {device.name}\n{device.log_text()}" for device in self.all)
