"""The Python server of the source (``claudiaoffice/claudia`` at 52af93e), started as the suite's server under test.

It is started the way ``tests/e2e/live.py`` starts it: ``python -m claudia_server`` with every app, sealed documents
in a folder of its own, no TLS, and passwords hashed at the lowest cost the settings allow; and as if behind a proxy,
so that it counts clients by the address in ``X-Forwarded-For``. It needs the source's packages in the environment
that runs pytest.
"""

from __future__ import annotations

import socket
import subprocess
import sys
import time
from collections.abc import Iterator
from contextlib import closing, contextmanager
from pathlib import Path

import httpx

START_SECONDS = 60.0
POLL_SECONDS = 0.2
STOP_SECONDS = 30.0


@contextmanager
def python_server(folder: Path) -> Iterator[str]:
    """A running Python server with its documents and state in ``folder``; yields its URL and stops it afterwards."""
    state = folder / "state"
    _lower_hashing_cost(state)
    port = _free_port()
    log = folder / "server.log"
    command = [sys.executable, "-m", "claudia_server", "--no-tls", "--host", "127.0.0.1", "--port", str(port)]
    # Counted by X-Forwarded-For, so that each test is a client of its own (D3017); it listens on this computer only.
    command += ["--behind-proxy", "--proxy-hops", "1"]
    command += ["--dir", str(folder / "documents"), "--state-dir", str(state)]
    with log.open("wb") as output:
        # The output goes to a file: a pipe nobody reads blocks the server once it is full (PROC-39 of the source).
        process = subprocess.Popen(command, stdout=output, stderr=subprocess.STDOUT)
    url = f"http://127.0.0.1:{port}"
    try:
        _wait_until_healthy(url, process, log)
        yield url
    finally:
        process.terminate()
        try:
            process.wait(timeout=STOP_SECONDS)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=STOP_SECONDS)


def _wait_until_healthy(url: str, process: subprocess.Popen[bytes], log: Path) -> None:
    deadline = time.monotonic() + START_SECONDS
    while True:
        if process.poll() is not None:
            raise RuntimeError(f"the Python server stopped while starting:\n{log.read_text(errors='replace')}")
        try:
            if httpx.get(f"{url}/api/health", timeout=POLL_SECONDS * 10).status_code == 200:
                return
        except httpx.TransportError:
            pass
        if time.monotonic() > deadline:
            raise RuntimeError(f"the Python server did not answer within {START_SECONDS:.0f}s; its log: {log}")
        time.sleep(POLL_SECONDS)  # polling a process we do not control, not synchronising tests


def _lower_hashing_cost(state: Path) -> None:
    # Imported here: only a run that starts the Python server needs its packages.
    from claudia_server.hub import DEFAULT_MAX_DOCUMENTS
    from claudia_server.kdf_policy import MIN_TARGET_SECONDS
    from claudia_server.server_settings import load_settings, save_settings

    settings = load_settings(state, default_max_documents=DEFAULT_MAX_DOCUMENTS)
    settings.security.kdf_target_seconds = MIN_TARGET_SECONDS
    save_settings(state, settings)


def _free_port() -> int:
    with closing(socket.socket()) as probe:
        probe.bind(("127.0.0.1", 0))
        port: int = probe.getsockname()[1]
        return port
