"""The conformance harness's pytest plugin (D3017): the fixtures that connect the suite to a running server by URL.

``pytest -p claudia_conformance --server-url http://127.0.0.1:8765 [--protocol 4] tests/conformance/suite``, or
``--python-server`` in place of the URL to start the source's Python server for the run.
"""

from __future__ import annotations

import hashlib
import secrets
from collections.abc import Iterator

import httpx
import pytest

from peer import WAIT_SECONDS, Server
from python_server import python_server


def pytest_addoption(parser: pytest.Parser) -> None:
    group = parser.getgroup("conformance", "the server the conformance suite runs against")
    group.addoption("--server-url", metavar="URL", help="where the server under test answers: http://host:port")
    group.addoption("--python-server", action="store_true", help="start the Python server of the source and test it")
    group.addoption(
        "--protocol", type=int, default=3, help="the protocol version the clients say in hello (default: 3)"
    )


@pytest.fixture(scope="session")
def server(pytestconfig: pytest.Config, tmp_path_factory: pytest.TempPathFactory) -> Iterator[Server]:
    """The server under test, as named on the command line."""
    url: str | None = pytestconfig.getoption("--server-url")
    protocol: int = pytestconfig.getoption("--protocol")
    if pytestconfig.getoption("--python-server"):
        if url is not None:
            pytest.fail("name either --server-url or --python-server, not both", pytrace=False)
        with python_server(tmp_path_factory.mktemp("python-server")) as started:
            yield Server(started, protocol=protocol)
        return
    if url is None:
        pytest.fail("no server to test: name one with --server-url http://host:port", pytrace=False)
    yield Server(url.rstrip("/"), protocol=protocol)


@pytest.fixture(scope="session")
def _run() -> str:
    """Tells this run's documents from those of an earlier run against the same server."""
    return secrets.token_hex(4)


@pytest.fixture
def doc(request: pytest.FixtureRequest, _run: str) -> str:
    """A document name of this test's own, so that tests share a server without sharing documents."""
    return "c-" + hashlib.sha256(f"{_run} {request.node.nodeid}".encode()).hexdigest()[:16]


@pytest.fixture
def http(server: Server) -> Iterator[httpx.Client]:
    """An HTTP client of the server under test, on the same URL as its WebSocket."""
    with httpx.Client(base_url=server.url, timeout=WAIT_SECONDS) as client:
        yield client
