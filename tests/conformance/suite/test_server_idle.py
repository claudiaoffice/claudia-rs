# Ported from packages/claudia-server/tests/test_server_idle.py at 52af93e (D3017)
"""A server that stops when nobody uses it (D434): the presence socket a page keeps."""

import pytest
from websockets.exceptions import InvalidStatus
from websockets.sync.client import connect

from peer import WAIT_SECONDS


def test_the_presence_socket_needs_no_login_and_keeps_the_origin_rule(server):
    url = f"ws{server.url.removeprefix('http')}/api/presence"
    with connect(url, additional_headers=server.headers(), open_timeout=WAIT_SECONDS) as ws:
        ws.send("anything at all")  # ignored
    with (
        pytest.raises(InvalidStatus) as refused,
        connect(url, additional_headers={**server.headers(), "Origin": "https://evil.example"}),
    ):
        pass
    # Changed for a real client: the source's 4403 is a close before the socket is accepted, which reaches a client on
    # the network as the HTTP answer 403 to its handshake.
    assert refused.value.response.status_code == 403
