# Ported from packages/claudia-server/tests/test_server_login_waits.py at 52af93e (D3017)
"""The waits after failed logins, at the door of a document: its ``hello`` (D1266, SEC-11). The counting itself is
``test_server_login_throttle.py``.
"""

from peer import Peer, refused
from people import ANN, ANN_PW

TOO_MANY = (4429, "too_many_tries")


def test_the_waits_are_on_by_default(server, doc):
    """A server made without a throttle of its own has one: three free failures, then a wait after the fourth."""
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    for _ in range(4):
        refused(server, doc=doc, user=ANN, password="Wrong-Horse-1")
    assert refused(server, doc=doc, user=ANN, password=ANN_PW) == TOO_MANY


def test_garbage_in_the_credentials_is_refused_and_does_not_break_the_counting(server, doc):
    Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True).close()
    for _ in range(5):
        peer = Peer(server, doc=doc, user=7, password=None)
        assert peer.hello["ok"] is False
        peer.close()
