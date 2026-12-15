# Ported from packages/claudia-server/tests/test_server_details_import.py at 52af93e (D3017)
"""A description and tags for a document that comes from a file: what the file already says, and what the person adds
(D438, D440; the manifest keeps them plain, D103)."""

import pytest

from downloads import downloaded
from listings import entry, listed
from peer import Peer
from people import ANN, ANN_PW
from uploads import importing, office_file, upload, uploaded, used_up, with_part

CORE = (
    '<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/'
    'core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">{body}</cp:coreProperties>'
)


def _office_xlsx(body: str) -> bytes:
    return with_part(office_file("xlsx"), "docProps/core.xml", CORE.format(body=body))


# --------------------------------------------------------------------------------------------- upload and import
def test_the_upload_answer_carries_what_the_file_says_for_the_person_to_keep_or_change(server, doc, http):
    answer = upload(http, _office_xlsx("<dc:description>Q3</dc:description><cp:keywords>a, b</cp:keywords>")).json()
    assert answer["description"] == "Q3" and answer["tags"] == ["a", "b"]
    plain = upload(http, office_file("xlsx")).json()
    assert plain["description"] == "" and plain["tags"] == []
    used_up(server, doc, answer["upload"])
    used_up(server, f"{doc}-plain", plain["upload"])


def test_a_claudia_file_tells_its_own_details(server, doc, http):
    peer = Peer(server, doc=doc, user=ANN, password=ANN_PW, app="computes", create=True)
    assert peer.request("set_details", {"password": ANN_PW, "description": "Plan", "tags": ["x"]})["ok"]
    # The source read the file off the server's disk; a client downloads it.
    _, data = downloaded(peer, ANN_PW)
    peer.close()
    answer = upload(http, data, name="plan.claudia").json()
    assert answer["description"] == "Plan" and answer["tags"] == ["x"]


def test_an_import_takes_the_description_and_tags_the_person_chose(server, doc, http):
    token = uploaded(http, office_file("xlsx"))
    peer = importing(server, doc, token, description="The *2026* budget", tags=["Finance", "2026"])
    answer = peer.hello
    peer.close()
    assert answer["ok"] and answer["result"]["imported"]["described"] is True
    shown = entry(http, doc, app="computes")
    assert shown["description"] == "The *2026* budget" and shown["tags"] == ["finance", "2026"]


def test_details_that_do_not_fit_stop_the_import_before_anything_is_made(server, doc, http):
    token = uploaded(http, office_file("xlsx"))
    peer = importing(server, doc, token, tags=["a,b"])
    answer = peer.hello
    peer.close()
    assert not answer["ok"] and answer["error"]["code"] == "bad_request"
    assert not listed(http, doc, app="computes")
    assert http.post(f"/api/uploads/{token}/place").status_code in {404, 409, 422, 400}, "still held or gone"
    used_up(server, f"{doc}-used", token)


@pytest.mark.parametrize("bad", [{"description": 5}, {"tags": "finance"}, {"tags": [1]}])
def test_details_of_the_wrong_kind_are_refused(server, doc, http, bad):
    token = uploaded(http, office_file("xlsx"))
    peer = importing(server, doc, token, **bad)
    answer = peer.hello
    peer.close()
    assert not answer["ok"] and answer["error"]["code"] == "bad_request"
    used_up(server, f"{doc}-used", token)
