# Ported from packages/claudia-server/tests/test_server_recovery.py at 52af93e (D3017)
"""The recovery key on the server (E2.2, D105): made by the owner, shown once, and a way back in."""

from peer import Peer, refused
from people import ANN, ANN_PW, BEN, BEN_PW, NEW_PW, add
from windows import answer


def test_a_new_document_says_that_it_was_just_made_and_an_old_one_does_not(server, doc):
    first = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert first.hello["result"]["created"] is True
    first.close()
    again = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert again.hello["result"].get("created", False) is False
    again.close()


def test_only_an_owner_may_ask_for_a_recovery_key(world):
    ben = world.join(BEN, BEN_PW)
    assert ben.request("new_recovery_key")["error"]["code"] == "forbidden"


def test_the_recovery_key_lets_a_person_in_with_a_new_password_in_one_step(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    key = ann.request("new_recovery_key")["result"]["recovery_key"]
    add(ann, BEN, BEN_PW, "editor")
    ann.close()
    # Changed for a server by URL: the source restarted the server here; Bertram has forgotten his password.
    hello = answer(server, doc, user=BEN, password=NEW_PW, recovery_key=key)
    assert hello["ok"] and hello["result"]["role"] == "editor" and hello["result"]["user"] == BEN
    again = Peer(server, doc=doc, user=BEN, password=NEW_PW)
    assert again.hello["ok"]
    again.close()
    assert refused(server, doc=doc, user=BEN, password=BEN_PW) == (4401, "unauthorized")


def test_a_wrong_recovery_key_is_turned_away_like_a_wrong_password(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    ann.request("new_recovery_key")
    ann.close()
    wrong = "-".join(["AAAA"] * 13)
    assert answer(server, doc, password=NEW_PW, recovery_key=wrong)["error"]["code"] == "unauthorized"
    again = Peer(server, doc=doc, user=ANN, password=ANN_PW)  # nothing changed
    assert again.hello["ok"]
    again.close()


def test_a_recovery_key_for_a_document_that_does_not_exist_is_turned_away_the_same_way(server, doc):
    hello = answer(server, f"{doc}-nothing-here", password=NEW_PW, recovery_key="-".join(["AAAA"] * 13))
    assert hello["error"]["code"] == "unauthorized"


def test_a_key_that_is_not_a_key_is_told_so(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    hello = answer(server, doc, password=NEW_PW, recovery_key="not a key")
    assert hello["error"]["code"] == "bad_request"
    assert "recovery key" in hello["error"]["message"]
