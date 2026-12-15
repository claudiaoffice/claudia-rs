"""The conformance harness's pytest plugin (D3017): the fixtures that connect the suite to a running server by URL.

``pytest -p claudia_conformance --server-url http://127.0.0.1:8765 [--protocol 4] tests/conformance/suite``, or
``--python-server`` in place of the URL to start the source's Python server for the run.
"""

from __future__ import annotations

import hashlib
import ipaddress
import itertools
import secrets
from collections.abc import Iterator
from dataclasses import replace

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


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line(
        "markers",
        "must_not_break(story): the test of a story's key risk (coding standards §2), as the source marked it",
    )


@pytest.fixture(scope="session")
def _target(pytestconfig: pytest.Config, tmp_path_factory: pytest.TempPathFactory) -> Iterator[Server]:
    """The server named on the command line, one for the whole run."""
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


@pytest.fixture
def server(_target: Server, _addresses: Iterator[str]) -> Server:
    """The server under test, as this test's client sees it: from an address of the test's own, so that the waits
    the server imposes on an address after failed logins (D1266 of the source) hold up no other test."""
    return replace(_target, address=next(_addresses))


@pytest.fixture(scope="session")
def _addresses() -> Iterator[str]:
    """One client address per test, never the same twice in a run: 10.0.0.1, 10.0.0.2, …"""
    return (str(ipaddress.IPv4Address((10 << 24) + number)) for number in itertools.count(1))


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
    with httpx.Client(base_url=server.url, headers=server.headers(), timeout=WAIT_SECONDS) as client:
        yield client
