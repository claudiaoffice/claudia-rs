# Ported from packages/claudia-server/tests/test_server_uid.py at 52af93e (D3017)
"""The random id of a document (D533): found by exact match, kept when a file is placed, never twice on a server."""

import json
import uuid

from listings import mine
from windows import made


def _make(server, name, app="computes"):
    """Make a document and return the welcome it was given."""
    with made(server, name, app=app) as peer:
        return peer.hello["result"]


def _lookup(http, uid):
    return http.post("/api/docs/lookup", json={"uid": uid})


def test_a_new_document_gets_a_random_uid_which_the_client_is_told_and_the_list_is_not(server, doc, http):
    welcome = _make(server, doc)
    parsed = uuid.UUID(welcome["uid"])
    assert (str(parsed), parsed.version) == (welcome["uid"], 4)
    # Left out for a server by URL: the source also read the uid from the manifest of the file on disk.
    listing = http.get("/api/docs").json()
    (row,) = mine(listing["documents"], doc)
    assert "uid" not in row
    assert welcome["uid"] not in json.dumps(listing)


def test_two_documents_never_share_a_uid(server, doc):
    assert _make(server, f"{doc}-one")["uid"] != _make(server, f"{doc}-two")["uid"]


def test_the_exact_uid_finds_the_document_and_says_where_it_is(server, doc, http):
    uid = _make(server, doc)["uid"]
    found = _lookup(http, uid)
    assert found.status_code == 200
    answer = found.json()
    assert (answer["app"], answer["id"]) == ("computes", doc)
    assert set(answer) == {"app", "id", "modified"}


def test_the_lookup_searches_every_app_of_the_server(server, doc, http):
    _make(server, f"{doc}-numbers")
    uid = _make(server, f"{doc}-words", app="composes")["uid"]
    assert _lookup(http, uid).json()["app"] == "composes"


def test_an_unknown_and_a_malformed_uid_get_the_same_answer(server, doc, http):
    _make(server, doc)
    unknown = _lookup(http, str(uuid.uuid4()))
    for bad in [doc, "", "0" * 36, str(uuid.uuid4()).upper(), 7, None, ["x"]]:
        refused = _lookup(http, bad)
        assert (refused.status_code, refused.json()) == (unknown.status_code, unknown.json())
    assert unknown.status_code == 404


def test_a_part_of_a_uid_finds_nothing(server, doc, http):
    uid = _make(server, doc)["uid"]
    assert _lookup(http, uid[:8]).status_code == 404
    assert _lookup(http, uid[:-1]).status_code == 404
