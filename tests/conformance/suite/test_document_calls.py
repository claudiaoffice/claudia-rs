# Ported from packages/claudia-server/tests/test_document_calls.py at 52af93e (D3017)
"""What a document process asks of the main process (E3.15 S3, #707, Q3 and Q6): the AI's model and the server's fonts.
What crosses the link comes back as it went, and a server of document processes answers ``@ai`` and its fonts as one
process did."""

from peer import Peer
from people import ANN, ANN_PW


def test_a_font_added_from_a_document_needs_an_administrator_the_main_process_knows(server, doc):
    with Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True) as ws:
        assert ws.hello["ok"], ws.hello
        params = {"family": "Lato", "admin": "not-a-sign-in", "licence": "OFL"}
        answer = ws.request("add_font_to_server", params)
        assert answer["error"]["code"] == "unauthorized"
