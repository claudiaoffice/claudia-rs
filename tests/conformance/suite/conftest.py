"""The suite's shared fixtures."""

from collections.abc import Iterator

import pytest

from peer import Server
from people import World


@pytest.fixture
def world(server: Server, doc: str) -> Iterator[World]:
    """Ann's text document with Bertram as an editor and Cornelia as a viewer; every window on it closes at the end."""
    opened = World(server, doc)
    yield opened
    opened.close()
