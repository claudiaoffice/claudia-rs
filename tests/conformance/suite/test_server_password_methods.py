# Ported from packages/claudia-server/tests/test_server_password_methods.py at 52af93e (D3017)
"""A request that confirms a password must not stop the server while it hashes (SEC-21, D1267).

At 0.75 s a hash per request would freeze every connection of the server for that long, and a person with a password
could ask in a loop. The hashing is done in a thread, behind the same cap as a login (SEC-03), before the request is
handled; the handler then finds the result ready.
"""

import pytest

from peer import Peer
from people import ANN, ANN_PW, NEW_PW


@pytest.fixture
def two_windows(server, doc):
    first = Peer(server, doc=doc, user=ANN, password=ANN_PW, create=True)
    second = Peer(server, doc=doc, user=ANN, password=ANN_PW)
    yield first, second
    second.close()
    first.close()


def test_the_work_really_is_done_by_the_request(two_windows):
    first, _ = two_windows
    assert first.request("set_details", {"password": ANN_PW, "description": "plan of the year", "tags": ["a"]})["ok"]
    assert first.request("download_claudia", {"password": ANN_PW})["result"]["format"] == "claudia"
    assert first.request("change_password", {"old_password": ANN_PW, "new_password": NEW_PW})["ok"]
    assert first.request("leave", {"password": "wrong-Pass-1"})["ok"] is False


def test_a_wrong_password_is_refused_as_before(two_windows):
    first, _ = two_windows
    answer = first.request("delete_document", {"password": "wrong-Pass-1"})
    assert answer["ok"] is False and answer["error"]["code"] == "unauthorized"
