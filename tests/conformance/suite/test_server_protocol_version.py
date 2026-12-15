# Ported from packages/claudia-server/tests/test_server_protocol_version.py at 52af93e (D3017)
"""The protocol version at the door (D2162, D2163, E3.2): a hello says which version the client speaks, and a server
refuses one it does not support, with its own close code, before it looks at the password. There is no backward
compatibility yet: a hello that names no version is refused like an old one."""

import pytest
from websockets.exceptions import ConnectionClosed

from peer import Peer
from people import ANN, ANN_PW

PROTOCOL_VERSION = 3  # what a client of protocol 3 sees (the Python server's version)


def _answer(server, doc, **extra):
    """``"ok"`` or ``(close code, error code)``."""
    hello = {"user": ANN, "password": ANN_PW, "create": True, "protocol": PROTOCOL_VERSION, **extra}
    with Peer(server, doc=doc, **hello) as peer:
        if peer.hello["ok"]:
            return "ok"
        with pytest.raises(ConnectionClosed) as closed:
            peer.receive()
        return closed.value.rcvd.code, peer.hello["error"]["code"]


def test_a_client_that_speaks_the_servers_version_comes_in(server, doc):
    assert _answer(server, doc) == "ok"


def test_a_client_that_names_no_version_is_refused_like_an_old_one(server, doc):
    assert _answer(server, doc, protocol=None) == (4426, "unsupported_protocol")


def test_a_version_the_server_does_not_support_is_refused_with_its_own_close_code(server, doc):
    assert _answer(server, doc, protocol=PROTOCOL_VERSION - 1) == (4426, "unsupported_protocol")
    assert _answer(server, doc, protocol=PROTOCOL_VERSION + 1) == (4426, "unsupported_protocol")


def test_a_version_that_is_not_a_number_is_a_malformed_hello(server, doc):
    assert _answer(server, doc, protocol="3") == (4400, "bad_request")


def test_the_description_names_the_versions_the_server_supports(http):
    described = http.get("/api/composes/protocol").json()
    assert described["supported"] == [PROTOCOL_VERSION]
    assert "unsupported_protocol" in described["errors"]


def test_a_refused_version_is_refused_before_the_password_and_does_not_count_as_a_wrong_try(server, doc):
    assert _answer(server, doc) == "ok"  # the document is there, with Ann's password
    for _ in range(6):  # more than the free tries of the login throttle (D1266)
        assert _answer(server, doc, protocol=PROTOCOL_VERSION + 1, password="wrong") == (4426, "unsupported_protocol")
    assert _answer(server, doc, create=False) == "ok"
