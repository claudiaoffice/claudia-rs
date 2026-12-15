# Ported from packages/claudia-server/tests/test_server_admission.py at 52af93e (D3017)
"""Who may make documents, how many there can be, and how many connections may wait to be let in (SEC-02).

Measured before this: 300 documents made without any credentials in 33 s, all of them kept, and no limit on sockets that
had connected but not yet logged in, so a flood of ``hello`` frames could queue behind the password hashing without end.
"""

from peer import Peer
from people import ANN, ANN_PW


# ---------------------------------------------------------------------------------------------- access secret
def test_without_a_secret_anybody_may_create_as_before(server, doc):
    with Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True) as peer:
        assert peer.hello["ok"], peer.hello
