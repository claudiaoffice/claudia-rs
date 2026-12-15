# Ported from packages/claudia-server/tests/test_server_sealed_app.py at 52af93e (D3017)
"""The sealed store through the real application: create, edit, and the answers of a sealed document at the door."""

import pytest

from peer import Peer, refused
from people import ANN, ANN_PW, VERA, VERA_PW


def test_a_wrong_password_an_unknown_name_and_a_missing_document_look_the_same(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    answers = {
        refused(server, doc=doc, user=ANN, password="wrong-Pass-1"),
        refused(server, doc=doc, user="Nobody", password=ANN_PW),
        refused(server, doc=f"{doc}-2", user=ANN, password=ANN_PW),
    }
    assert answers == {(4401, "unauthorized")}


def test_a_viewer_reads_while_the_document_is_open_but_cannot_write(world):
    vera = world.join(VERA, VERA_PW)
    assert vera.hello["result"]["role"] == "viewer"
    paragraph = vera.request("paragraphs")["result"]["paragraphs"][0]["id"]
    where = {"paragraph": paragraph, "start": 0, "end_paragraph": paragraph, "end": 0}
    assert vera.request("replace_text", {**where, "text": "5"})["error"]["code"] == "forbidden"


@pytest.mark.parametrize("who", ["owner", "newcomer"])
def test_somebody_who_is_not_a_person_of_the_document_cannot_create_it_again(server, doc, who):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    user, password = (ANN, "wrong-Pass-1") if who == "owner" else ("Mallory", "Mallory-Pass-1")
    assert refused(server, doc=doc, user=user, password=password, create=True) == (4401, "unauthorized")
