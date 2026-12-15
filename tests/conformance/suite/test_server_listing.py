# Ported from packages/claudia-server/tests/test_server_listing.py at 52af93e (D3017)
"""The list of documents on a server: ``GET /api/docs`` (supersedes D50's "no list")."""

from listings import entry, listed
from peer import Peer
from people import ANN, ANN_PW, BEN, BEN_PW, VERA, VERA_PW, add
from windows import made


def _change(peer):
    """One step in the history of a text: a word in its first paragraph."""
    (first, *_) = peer.request("paragraphs", {})["result"]["paragraphs"]
    params = {"paragraph": first["id"], "start": 0, "end_paragraph": first["id"], "end": 0, "text": "one"}
    answer = peer.request("replace_text", params)
    assert answer["ok"], answer


def _with_a_person(server, doc, name, password, role):
    """The owner of ``doc`` lets ``name`` in as ``role``, through the protocol."""
    with made(server, doc) as owner:
        add(owner, name, password, role)


def test_documents_are_listed_with_app_time_and_people_online(server, doc, http):
    alpha, beta = f"{doc}-alpha", f"{doc}-beta"
    for doc_id in (alpha, beta):
        peer = made(server, doc_id)
        if doc_id == beta:
            _change(peer)
            found = listed(http, alpha, beta)
            assert {d["id"]: d["online"] for d in found} == {alpha: 0, beta: 1}
        peer.close()
    found = listed(http, alpha, beta)
    assert [d["id"] for d in found] == [beta, alpha], "most recently changed first"
    assert all(set(d) == {"id", "app", "modified", "online", "description", "tags"} for d in found)
    assert found[0]["app"] == "composes" and found[0]["modified"].endswith("Z")


def test_the_list_shows_no_names_and_no_content(server, doc, http):
    made(server, doc).close()
    text = str(entry(http, doc))
    assert ANN not in text and ANN_PW not in text


# ------------------------------------------------------------------------- description and tags (plain manifest)
def test_the_list_carries_description_and_tags_and_empty_ones_by_default(server, doc, http):
    made(server, doc).close()
    shown = entry(http, doc)
    assert shown["description"] == "" and shown["tags"] == []
    assert set(shown) == {"id", "app", "modified", "online", "description", "tags"}


def test_the_owner_sets_description_and_tags_and_anyone_can_read_them_in_the_list(server, doc, http):
    with made(server, doc) as sock:
        frame = sock.request(
            "set_details",
            {"password": ANN_PW, "description": "Q3 **budget**", "tags": ["Finance", "q3"]},
        )
        assert frame["ok"] and frame["result"] == {"description": "Q3 **budget**", "tags": ["finance", "q3"]}
    shown = entry(http, doc)
    assert shown["description"] == "Q3 **budget**" and shown["tags"] == ["finance", "q3"]


def test_a_wrong_password_cannot_change_the_details(server, doc, http):
    with made(server, doc) as sock:
        wrong = sock.request("set_details", {"password": "Not-The-Password-3", "description": "x", "tags": []})
        assert not wrong["ok"] and wrong["error"]["code"] == "unauthorized"
    shown = entry(http, doc)
    assert shown["description"] == "" and shown["tags"] == []


def test_an_editor_may_change_the_details_with_their_own_password(server, doc, http):
    _with_a_person(server, doc, BEN, BEN_PW, "editor")
    with Peer(server, doc=doc, user=BEN, password=BEN_PW) as other:
        assert other.hello["ok"], other.hello
        done = other.request("set_details", {"password": BEN_PW, "description": "by bob", "tags": ["B"]})
        assert done["ok"] and done["result"] == {"description": "by bob", "tags": ["b"]}
        wrong = other.request("set_details", {"password": ANN_PW, "description": "x", "tags": []})
        assert not wrong["ok"] and wrong["error"]["code"] == "unauthorized"  # the owner's password is not bob's
    shown = entry(http, doc)
    assert shown["description"] == "by bob" and shown["tags"] == ["b"]


def test_a_viewer_cannot_change_the_details(server, doc, http):
    _with_a_person(server, doc, VERA, VERA_PW, "viewer")
    with Peer(server, doc=doc, user=VERA, password=VERA_PW) as other:
        assert other.hello["ok"], other.hello
        refused = other.request("set_details", {"password": VERA_PW, "description": "x", "tags": []})
        assert not refused["ok"] and refused["error"]["code"] == "forbidden"
    shown = entry(http, doc)
    assert shown["description"] == "" and shown["tags"] == []


def test_details_that_do_not_fit_are_refused_with_a_sentence(server, doc):
    with made(server, doc) as sock:
        too_long = sock.request("set_details", {"password": ANN_PW, "description": "x" * 5000, "tags": []})
        assert not too_long["ok"] and too_long["error"]["code"] == "command_error"
        many = sock.request(
            "set_details",
            {"password": ANN_PW, "description": "", "tags": [f"t{i}" for i in range(50)]},
        )
        assert not many["ok"] and many["error"]["code"] == "command_error"
