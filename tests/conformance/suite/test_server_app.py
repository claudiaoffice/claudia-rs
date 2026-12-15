# Ported from packages/claudia-server/tests/test_server_app.py at 52af93e (D3017)
"""The FastAPI application over a real WebSocket (ported from the demo's app tests, rewritten for name + password).

Starlette's test client speaks the same protocol as a browser or the desktop client, without opening a port.
"""

import json
import re

import pytest
from websockets.exceptions import ConnectionClosed, InvalidStatus
from websockets.sync.client import connect

from peer import WAIT_SECONDS, Peer, refused
from people import ANN, ANN_PW, BEN, BEN_PW, add


def _first_paragraph(peer):
    return peer.request("paragraphs")["result"]["paragraphs"][0]


def _type(peer, text, paragraph):
    """Types ``text`` at the start of ``paragraph``: the edit of a text that ``insert`` was for the list."""
    where = {"paragraph": paragraph, "start": 0, "end_paragraph": paragraph, "end": 0}
    return peer.request("replace_text", {**where, "text": text})


def test_logging_in_to_an_existing_document_needs_its_name_and_password(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    add(ann, BEN, BEN_PW, "editor")
    ann.close()
    peer = Peer(server, doc=doc, user="bertram", password=BEN_PW)  # (the spelling of the name does not matter)
    assert peer.hello["result"]["role"] == "editor" and peer.hello["result"]["user"] == BEN
    peer.close()


def test_hello_carries_the_locale_over_the_wire_and_falls_back_on_a_bad_one(server, doc):
    """E5.7, D31: a real websocket round-trip of what test_server_hub.py already checks at the hub level. Each
    connection brings its own locale (it is not remembered on the document), so one person reconnecting with a
    different one is enough to show that — no second account needed."""
    plain = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert plain.hello["result"]["locale"] == "en"
    plain.close()
    german = Peer(server, doc=doc, user=ANN, password=ANN_PW, locale="de-DE")
    assert german.hello["result"]["locale"] == "de-DE"
    german.close()
    garbled = Peer(server, doc=doc, user=ANN, password=ANN_PW, locale="not a locale!")
    assert garbled.hello["result"]["locale"] == "en"
    garbled.close()


def test_a_wrong_password_an_unknown_name_and_a_missing_document_look_the_same(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    answers = {
        refused(server, doc=doc, user=ANN, password="Not-The-Password-1"),
        refused(server, doc=doc, user="Nobody", password=ANN_PW),
        refused(server, doc=f"{doc}-2", user=ANN, password=ANN_PW),
    }
    assert answers == {(4401, "unauthorized")}


def test_the_name_ai_cannot_log_in_or_create(server, doc):
    assert refused(server, doc=doc, user="ai", password=ANN_PW, create=True) == (4401, "unauthorized")
    peer = Peer(server, doc=doc, user="AI", password=ANN_PW, create=True)
    assert "ai" in peer.hello["error"]["message"]
    peer.close()


def test_creating_needs_an_acceptable_name_and_password_and_leaves_nothing_behind(server, doc):
    code, error = refused(server, doc=doc, user=ANN, password="short", create=True)
    assert (code, error) == (4400, "bad_request")
    code, error = refused(server, doc=doc, user="Annabelle\nBertram", password=ANN_PW, create=True)
    assert (code, error) == (4400, "bad_request")
    assert refused(server, doc=doc, user=ANN, password="short") == (4401, "unauthorized"), "no document, no user"


def test_creating_a_document_that_exists_is_just_logging_in(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    assert refused(server, doc=doc, user="Mallory", password="Mallory-Pass-1", create=True) == (4401, "unauthorized")
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()  # the owner may pass the flag again


def test_failed_handshakes_close_with_a_code(server, doc):
    # A raw socket: the first frames here are no hello at all, which a ``Peer`` cannot send.
    url = server.socket_url("composes", doc)
    with connect(url, additional_headers=server.headers(), open_timeout=WAIT_SECONDS) as ws:
        ws.send("not json")
        assert json.loads(ws.recv(timeout=WAIT_SECONDS))["error"]["code"] == "bad_request"
        with pytest.raises(ConnectionClosed) as closed:
            ws.recv(timeout=WAIT_SECONDS)
        assert closed.value.rcvd.code == 4400
    with connect(url, additional_headers=server.headers(), open_timeout=WAIT_SECONDS) as ws:
        ws.send(json.dumps({"id": 1, "method": "ping"}))
        assert json.loads(ws.recv(timeout=WAIT_SECONDS))["error"]["message"].startswith(
            "the first message must be hello"
        )
        with pytest.raises(ConnectionClosed) as closed:
            ws.recv(timeout=WAIT_SECONDS)
        assert closed.value.rcvd.code == 4400


def test_document_ids_are_validated(server):
    for bad in ("dot.dot", "has%20space", "x" * 65, "%C3%A4"):
        assert refused(server, doc=bad, user=ANN, password=ANN_PW, create=True) == (4400, "bad_request"), bad


# --------------------------------------------------------------------------------------- working
def test_two_people_see_each_others_edits_and_the_response_comes_last(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    add(ann, BEN, BEN_PW, "editor")
    ben = Peer(server, doc=doc, user=BEN, password=BEN_PW)
    paragraph = _first_paragraph(ann)["id"]
    ann.pushed, ben.pushed = [], []
    response = _type(ann, "5", paragraph)
    assert response["ok"]
    revision = response["result"]["revision"]
    assert [f["data"]["revision"] for f in ann.pushed if f["event"] == "command"] == [revision]
    assert _first_paragraph(ben)["text"] == "5"
    assert any(f["event"] == "command" and f["data"]["author"] == ANN for f in ben.pushed)
    ann.close(), ben.close()


def test_a_closed_client_does_not_disturb_the_others(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    add(ann, BEN, BEN_PW, "editor")
    ben = Peer(server, doc=doc, user=BEN, password=BEN_PW)
    ben.close()
    assert _type(ann, "5", _first_paragraph(ann)["id"])["ok"]
    ann.close()


def test_binary_frames_are_handled(server, doc):
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    peer.socket.send(b'{"id": 9, "method": "ping"}')
    assert peer.wait_for(9)["ok"] is True
    peer.close()


def test_presence_and_locks_over_the_websocket(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    add(ann, BEN, BEN_PW, "editor")
    ben = Peer(server, doc=doc, user=BEN, password=BEN_PW)
    paragraph = _first_paragraph(ann)["id"]
    _type(ann, "12", paragraph)
    assert ann.request("lock", {"regions": [{"kind": "text", "paragraph": paragraph, "start": 0, "end": 1}]})["ok"]
    assert _type(ben, "5", paragraph)["error"]["code"] == "locked"
    ann.close()  # a dropped connection releases the lock
    _wait_until_left(ben, ANN)
    assert _type(ben, "5", paragraph)["ok"]
    ben.close()


def _wait_until_left(peer, user):
    """Waits for the event that ``user`` has gone: the server has let go of what they held by then."""
    frames = iter(peer.pushed)
    while True:
        frame = next(frames, None) or peer.receive()
        if frame.get("event") == "left" and frame["data"]["user"] == user:
            return


# ------------------------------------------------------------------------------------- browsers
def test_origin_rules(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True, headers={"Origin": server.url}).close()
    with pytest.raises(InvalidStatus) as refused_origin:  # the page came from elsewhere: refused before the socket
        Peer(server, doc=doc, user=ANN, password=ANN_PW, headers={"Origin": "https://evil.example"})
    assert refused_origin.value.response.status_code == 403


def test_the_landing_page_names_no_secrets(http):
    assert not re.search(r"token|secret|key", http.get("/").text, re.IGNORECASE)


def test_a_refused_request_is_answered_in_the_language_of_the_connection(server, doc):
    """E5.7, D31, D322: the locale of ``hello`` is the language of every message the server writes for that window."""
    german = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True, locale="de")
    english = Peer(server, doc=doc, user=ANN, password=ANN_PW, locale="en")
    asked = {"limit": 0}
    assert german.request("log", asked)["error"]["message"] == "log: limit muss von 1 bis 5000 gehen"
    assert english.request("log", asked)["error"]["message"] == "log: limit must be from 1 to 5000"
    german.close()
    english.close()


def test_a_refused_hello_is_answered_in_the_language_of_the_connection(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    wrong = Peer(server, doc=doc, user=ANN, password="Not-The-Password-1", locale="de")
    assert wrong.hello["error"]["message"] == "Anmeldedaten fehlen oder sind falsch"
    wrong.close()


@pytest.mark.xfail(
    strict=True,
    reason="the Python server answers this in English: its document process turns the refusal into text before the "
    "locale is applied (document_side.py:321 at 52af93e); only the source's in-process server said it in German. "
    "The Rust server must pass, and then this mark goes",
)
def test_a_reserved_name_is_refused_in_the_language_of_the_connection(server, doc):
    """The second half of the source's test above: asking as "AI" in German."""
    with Peer(server, doc=doc, user="AI", password=ANN_PW, create=True, locale="de") as reserved:
        assert "der KI" in reserved.hello["error"]["message"]


def test_a_message_in_a_language_without_a_catalog_stays_english(server, doc):
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True, locale="fr")
    assert peer.request("log", {"limit": 0})["error"]["message"] == "log: limit must be from 1 to 5000"
    peer.close()


def test_a_language_chosen_while_connected_is_the_language_of_the_next_answer(server, doc):
    """D323: ``set_locale`` is for a person who switches the interface language without reconnecting."""
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True, locale="en")
    asked = {"limit": 0}
    assert peer.request("log", asked)["error"]["message"] == "log: limit must be from 1 to 5000"
    assert peer.request("set_locale", {"locale": "de"})["result"] == {"locale": "de"}
    assert peer.request("log", asked)["error"]["message"] == "log: limit muss von 1 bis 5000 gehen"
    peer.close()
