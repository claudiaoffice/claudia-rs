# Ported from packages/claudia-server/tests/test_server_hosts.py at 52af93e (D3017)
"""A server answers only to its own names, so a web page cannot reach it by rebinding its DNS name (SEC-01).

Before this, the Origin check trusted the ``Host`` header the page itself sent: a page at ``evil.example`` whose name
was pointed at 127.0.0.1 sent ``Host: evil.example`` and ``Origin: http://evil.example``, the two matched, and the page
could list, create and try passwords on the documents of a server on its visitor's computer.
"""

import json
import socket
from urllib.parse import urlsplit

import pytest
from websockets.exceptions import InvalidStatus
from websockets.sync.client import ClientConnection, connect

from listings import listed
from peer import WAIT_SECONDS
from people import ANN, ANN_PW

REBOUND = "http://evil.example:8765"


def _hello(server, create=True):
    params = {"protocol": server.protocol, "user": ANN, "password": ANN_PW, "create": create}
    return {"id": 1, "method": "hello", "params": params}


def _socket_as(server, base, doc, headers=None) -> ClientConnection:
    """The socket of ``doc`` on the server, opened as a client does that reached it by the name in ``base``: the
    connection goes to the server, the ``Host`` header names ``base``: a raw socket, as a ``Peer`` cannot connect to
    one address by the name of another."""
    where = urlsplit(server.url)
    sock = socket.create_connection((where.hostname, where.port), timeout=WAIT_SECONDS)
    url = f"ws://{urlsplit(base).netloc}/api/composes/docs/{doc}/ws"
    return connect(url, sock=sock, additional_headers={**server.headers(), **(headers or {})})


def _as(base):
    """The headers of an HTTP request to the server by the name in ``base``."""
    return {"Host": urlsplit(base).netloc}


# ------------------------------------------------------------------- the attack, over the real app
def test_a_rebound_name_cannot_use_the_http_api(http):
    for path in ("/api/docs", "/api/health", "/api/protocol", "/api/swagger", "/"):
        assert http.get(path, headers=_as(REBOUND)).status_code == 403, path


def test_a_rebound_name_cannot_create_a_document_even_when_origin_and_host_match(server, doc, http):
    """The measured attack of SEC-01: both headers name the page itself, so the Origin check alone said yes."""
    with pytest.raises(InvalidStatus) as closed, _socket_as(server, REBOUND, doc, {"Origin": REBOUND}) as ws:
        ws.send(json.dumps(_hello(server)))
        ws.recv(timeout=WAIT_SECONDS)
    # Changed for a real client: the source's 4403 is a close before the socket is accepted, which reaches a client
    # on the network as the HTTP answer 403 to its handshake.
    assert closed.value.response.status_code == 403
    assert not listed(http, doc)


def test_a_client_that_sends_no_origin_is_refused_too_when_the_name_is_not_ours(server, doc):
    with pytest.raises(InvalidStatus) as closed, _socket_as(server, REBOUND, doc):
        pass
    assert closed.value.response.status_code == 403  # the source's 4403, as a client on the network sees it


def test_the_refusal_says_how_to_add_a_name(http):
    reply = http.get("/api/health", headers=_as(REBOUND))
    assert "--allow-host" in reply.text


def test_a_preflight_from_a_rebound_name_gets_no_cors_headers(http):
    """The host check is the outermost layer, so even the CORS middleware never answers for a name that is not ours."""
    # The source configured https://app.example as an allowed origin; the standard server has none to configure.
    reply = http.options(
        "/api/docs",
        headers={**_as(REBOUND), "Origin": "https://app.example", "Access-Control-Request-Method": "GET"},
    )
    assert reply.status_code == 403
    assert "access-control-allow-origin" not in reply.headers


# ------------------------------------------------------------------ what must keep working
@pytest.mark.parametrize(
    "base",
    [
        "http://localhost",
        "http://localhost:8765",
        "http://127.0.0.1:8765",
        "http://[::1]:8765",
        "http://192.168.1.20:8765",
    ],
)
def test_the_servers_own_addresses_work_for_http_and_websockets(server, doc, http, base):
    assert http.get("/api/docs", headers=_as(base)).status_code == 200
    with _socket_as(server, base, doc, {"Origin": base}) as ws:
        ws.send(json.dumps(_hello(server)))
        assert json.loads(ws.recv(timeout=WAIT_SECONDS))["ok"]
    assert listed(http, doc)
