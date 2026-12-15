# Ported from packages/claudia-server/tests/test_server_suite.py at 52af93e (D3017)
"""One server, several apps (D430, D431, D432): the suite of modules, its addresses and its shared limits."""

import json
from typing import Any

from websockets.sync.client import connect

from listings import mine
from peer import WAIT_SECONDS, Server, refused
from people import ANN, ANN_PW, BEN, BEN_PW
from windows import answer

APPS = ["computes", "composes", "creates"]  # every app of the standard server, in the order it names them


def _at_the_old_address(server: Server, doc: str, **extra: Any) -> dict[str, Any]:
    """The answer to Ann's hello at the old address of ``doc``, ``/api/docs/<doc>/ws``, which names no app: a raw
    socket, as a ``Peer`` opens the address of an app; ``create`` unless ``extra`` says otherwise."""
    params = {"protocol": server.protocol, "user": ANN, "password": ANN_PW, "create": True, **extra}
    url = f"ws{server.url.removeprefix('http')}/api/docs/{doc}/ws"
    with connect(url, additional_headers=server.headers(), open_timeout=WAIT_SECONDS) as socket:
        socket.send(json.dumps({"id": 1, "method": "hello", "params": params}))
        hello: dict[str, Any] = json.loads(socket.recv(timeout=WAIT_SECONDS))
        return hello


def _apps(documents, *doc_ids):
    """The ids and apps of the entries of ``documents`` for ``doc_ids``."""
    return [(d["id"], d["app"]) for d in mine(documents, *doc_ids)]


# ----------------------------------------------------------------------------------------------- over the network
def test_the_list_names_every_app_and_the_documents_of_all_of_them(server, doc, http):
    assert answer(server, doc, app="creates", create=True)["ok"]
    body = http.get("/api/docs").json()
    assert body["apps"] == APPS
    assert body["app"] is None, "no single app to greet as"
    assert _apps(body["documents"], doc) == [(doc, "creates")]
    creates = http.get("/api/creates/docs").json()
    assert creates["app"] == "creates" and _apps(creates["documents"], doc) == [(doc, "creates")]
    assert all(d["app"] == "creates" for d in creates["documents"])
    composes = http.get("/api/composes/docs").json()
    assert composes["app"] == "composes" and _apps(composes["documents"], doc) == []
    assert http.get("/api/nonesuch/docs").status_code == 404


def test_the_same_id_can_live_in_two_apps_and_each_is_its_own_document(server, doc, http):
    first = answer(server, doc, app="composes", create=True)
    second = answer(server, doc, user=BEN, password=BEN_PW, app="computes", create=True)
    assert first["ok"] and first["result"]["app"] == "composes" and first["result"]["created"]
    assert second["ok"] and second["result"]["app"] == "computes" and second["result"]["created"]
    listed = http.get("/api/docs").json()["documents"]
    assert sorted(_apps(listed, doc)) == [(doc, "composes"), (doc, "computes")]


def test_an_app_the_server_does_not_serve_is_not_found(server, doc):
    closed, error = refused(server, doc=doc, user=ANN, password=ANN_PW, app="nonesuch", create=True)
    assert error == "not_found" and closed == 4404


def test_the_old_address_opens_the_first_app_that_has_the_id(server, doc):
    assert answer(server, doc, app="creates", create=True)["ok"]
    again = _at_the_old_address(server, doc, create=False)
    assert again["ok"] and again["result"]["app"] == "creates"


def test_the_old_address_makes_a_new_document_in_the_app_hello_names_else_in_the_first(server, doc):
    assert _at_the_old_address(server, f"{doc}-one")["result"]["app"] == APPS[0]
    assert _at_the_old_address(server, f"{doc}-two", app="creates")["result"]["app"] == "creates"


def test_the_protocol_is_described_per_app(http):
    assert http.get("/api/creates/protocol").status_code == 200
    assert http.get("/api/protocol").json() == http.get(f"/api/{APPS[0]}/protocol").json()
    assert http.get("/api/nonesuch/protocol").status_code == 404


# ------------------------------------------------------------------------------------------------------ /api/health
def test_health_names_the_apps_of_the_server_to_anyone(http):
    """A shell checks what a server runs even where the document list is behind a secret (D444)."""
    body = http.get("/api/health").json()
    assert body == {"ok": True, "apps": APPS}
