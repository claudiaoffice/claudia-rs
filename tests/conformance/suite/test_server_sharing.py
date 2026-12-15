# Ported from packages/claudia-server/tests/test_server_sharing.py at 52af93e (D3017)
"""Owners add people to their document (the way a second person gets in)."""

from peer import Peer
from people import ANN, ANN_PW, BEN, BEN_PW


def test_over_the_wire_the_second_person_gets_in(server, doc):
    ann = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    assert ann.hello["ok"]
    frame = ann.request("add_user", {"name": BEN, "password": BEN_PW})
    assert frame["ok"] and frame["result"]["role"] == "editor"
    ben = Peer(server, doc=doc, user=BEN, password=BEN_PW)
    assert ben.hello["ok"] and ben.hello["result"]["user"] == BEN
    ben.close()
    ann.close()
